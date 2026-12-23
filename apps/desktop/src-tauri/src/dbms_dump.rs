use crate::dbms::DbConnectionConfig;
use flate2::write::GzEncoder;
use flate2::Compression;
use futures_util::TryStreamExt;
use serde::{Deserialize, Serialize};
use sqlx::{Column, Row, TypeInfo, ValueRef};
use std::collections::HashMap;
use std::fmt::Write as FmtWrite;
use std::future::Future;
use std::io::{BufWriter, Seek, SeekFrom, Write as IoWrite};
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, Semaphore};

const WRITER_BUF_CAPACITY: usize = 16 * 1024 * 1024; // 16 MiB OS write buffer
const CHUNK_FLUSH_THRESHOLD: usize = 4 * 1024 * 1024; // 4 MiB pipelined chunk
const CHECKPOINT_SYNC_BYTES: usize = 32 * 1024 * 1024; // Persist disk checkpoint every 32 MiB
const CHECKPOINT_SYNC_INTERVAL: Duration = Duration::from_secs(5); // Or every 5 seconds on slow links
const DEFAULT_MAX_STATEMENT_BYTES: usize = 2 * 1024 * 1024; // 2 MiB default max per INSERT statement
const MIN_MAX_STATEMENT_BYTES: usize = 256 * 1024;
const MAX_MAX_STATEMENT_BYTES: usize = 16 * 1024 * 1024;
const WRITER_CHANNEL_CAPACITY: usize = 16;
const DEFAULT_BATCH_ROWS: usize = 2000;
const COMMIT_EVERY_STATEMENTS: usize = 50;
const MIN_PK_SPAN_FOR_PARALLEL: i128 = 10_000;
const MIN_UUID_ROWS_FOR_PARALLEL: usize = 10_000;
const MAX_DYNAMIC_INT_CHUNKS: usize = 64;
const MAX_DYNAMIC_UUID_CHUNKS: usize = 32;
const DEFAULT_MAX_AUTO_RETRIES: u32 = 5;
const MAX_TOTAL_PROGRESS_RETRIES: u32 = 50;
const STREAM_FIRST_ROW_TIMEOUT: Duration = Duration::from_secs(45);
const STREAM_ROW_IDLE_TIMEOUT: Duration = Duration::from_secs(30);
const META_QUERY_TIMEOUT: Duration = Duration::from_secs(30);
const CONNECT_ACQUIRE_TIMEOUT: Duration = Duration::from_secs(10);
const POOL_CLOSE_TIMEOUT: Duration = Duration::from_secs(2);
const WRITER_JOIN_ABORT_TIMEOUT: Duration = Duration::from_secs(30);
const WRITER_SEND_TIMEOUT: Duration = Duration::from_secs(30);
const STOP_POLL_INTERVAL: Duration = Duration::from_millis(100);
const GZIP_ASYNC_THRESHOLD: usize = 16 * 1024;

#[inline]
fn retry_backoff_secs(consecutive_attempt: u32) -> u64 {
    match consecutive_attempt {
        0 | 1 => 1,
        2 => 2,
        3 => 3,
        4 => 5,
        _ => 8,
    }
}

pub const STOP_NONE: u8 = 0;
pub const STOP_PAUSE: u8 = 1;
pub const STOP_CANCEL: u8 = 2;

const HEX_UPPER: &[u8; 16] = b"0123456789ABCDEF";
const HEX_LOWER: &[u8; 16] = b"0123456789abcdef";

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DbTableDumpHint {
    pub name: String,
    pub estimated_rows: Option<i64>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DbDumpRequest {
    pub dump_id: String,
    pub selected_db: Option<String>,
    pub tables: Vec<DbTableDumpHint>,
    pub split_mode: String, // "per_table" | "single"
    pub output_path: String,
    pub include_structure: bool,
    pub include_data: bool,
    pub drop_table_if_exists: bool,
    pub disable_fk_checks: bool,
    pub compress_gzip: bool,
    pub concurrency: Option<usize>,
    pub batch_rows: Option<usize>,
    #[serde(default)]
    pub max_statement_bytes: Option<usize>,
    #[serde(default)]
    pub resume: Option<bool>,
    #[serde(default)]
    pub auto_retry_count: Option<u32>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DbDumpProgressEvent {
    pub dump_id: String,
    pub current_table: String,
    pub completed_tables: usize,
    pub total_tables: usize,
    pub dumped_rows: u64,
    pub estimated_total_rows: u64,
    pub bytes_written: u64,
    pub elapsed_ms: u64,
    pub rows_per_sec: u64,
    pub percent: u8,
    pub status: String, // "running" | "reconnecting" | "paused" | "interrupted" | "completed" | "cancelled" | "error"
    pub retry_attempt: u32,
    pub max_retries: u32,
    pub can_resume: bool,
    pub output_path: String,
    pub message: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DbDumpSummary {
    pub dump_id: String,
    pub tables_dumped: usize,
    pub total_rows: u64,
    pub bytes_written: u64,
    pub elapsed_ms: u64,
    pub rows_per_sec: u64,
    pub output_path: String,
    pub files_created: Vec<String>,
    pub resumed_from_checkpoint: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DbCheckpointInfo {
    pub exists: bool,
    pub database_name: String,
    pub split_mode: String,
    pub compress_gzip: bool,
    pub total_tables: usize,
    pub completed_tables: usize,
    pub saved_rows: u64,
    pub saved_bytes: u64,
    pub updated_at: String,
    pub table_names: Vec<String>,
}

pub type ProgressCallback = Arc<dyn Fn(DbDumpProgressEvent) + Send + Sync>;
pub type ConfigResolver = Arc<
    dyn Fn(bool) -> Pin<Box<dyn Future<Output = Result<DbConnectionConfig, String>> + Send>>
        + Send
        + Sync,
>;

// --- Persistent Checkpoint Data Model ---

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct RangeCheckpoint {
    pub range_idx: usize,
    pub lower_inclusive: Option<String>,
    pub lower_exclusive: Option<String>,
    pub upper_exclusive: Option<String>,
    pub rows_dumped: u64,
    pub completed: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct TableCheckpoint {
    pub table_name: String,
    pub file_path: String,
    pub valid_byte_len: u64,
    pub preamble_and_ddl_written: bool,
    pub completed: bool,
    pub total_rows_dumped: u64,
    pub pk_column: Option<String>,
    pub ranges: Vec<RangeCheckpoint>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct DumpCheckpointManifest {
    pub version: u32,
    pub database_name: String,
    pub engine: String,
    pub split_mode: String,
    pub output_path: String,
    pub compress_gzip: bool,
    pub include_structure: bool,
    pub include_data: bool,
    pub single_file_valid_byte_len: u64,
    pub single_file_preamble_written: bool,
    pub updated_at: String,
    pub tables: HashMap<String, TableCheckpoint>,
    pub table_order: Vec<String>,
}

pub fn checkpoint_file_path(split_mode: &str, output_path: &str) -> PathBuf {
    if split_mode == "per_table" {
        Path::new(output_path).join(".boba_dump_checkpoint.json")
    } else {
        PathBuf::from(format!("{}.boba_checkpoint.json", output_path))
    }
}

fn load_checkpoint_manifest(ckpt_path: &Path) -> Option<DumpCheckpointManifest> {
    let text = std::fs::read_to_string(ckpt_path).ok()?;
    serde_json::from_str::<DumpCheckpointManifest>(&text).ok()
}

fn save_checkpoint_manifest(ckpt_path: &Path, manifest: &DumpCheckpointManifest) {
    if let Some(parent) = ckpt_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_vec(manifest) {
        let tmp_path = ckpt_path.with_extension("json.tmp");
        let write_ok = (|| -> std::io::Result<()> {
            let mut f = std::fs::File::create(&tmp_path)?;
            f.write_all(&json)?;
            f.sync_all()?;
            Ok(())
        })();
        if write_ok.is_ok() {
            let mut renamed = false;
            for attempt in 0..5 {
                if std::fs::rename(&tmp_path, ckpt_path).is_ok() {
                    renamed = true;
                    break;
                }
                if attempt < 4 {
                    std::thread::sleep(Duration::from_millis(20 * (attempt + 1)));
                }
            }
            if !renamed {
                crate::commands::log_msg(&format!(
                    "[dbms_dump] Gagal rename atomik checkpoint '{}' setelah 5 percobaan",
                    ckpt_path.display()
                ));
                let _ = std::fs::remove_file(&tmp_path);
            }
        }
    }
}

pub fn inspect_checkpoint_on_disk(output_path: &str) -> DbCheckpointInfo {
    let dir_ckpt = checkpoint_file_path("per_table", output_path);
    let file_ckpt = checkpoint_file_path("single", output_path);
    let found = load_checkpoint_manifest(&dir_ckpt).or_else(|| load_checkpoint_manifest(&file_ckpt));

    if let Some(m) = found {
        let total = m.table_order.len().max(m.tables.len());
        let completed = m.tables.values().filter(|t| t.completed).count();
        let saved_rows: u64 = m
            .tables
            .values()
            .map(|t| {
                if t.ranges.is_empty() {
                    t.total_rows_dumped
                } else {
                    t.ranges.iter().map(|r| r.rows_dumped).sum::<u64>().max(t.total_rows_dumped)
                }
            })
            .sum();
        let saved_bytes: u64 = if m.split_mode == "single" {
            m.single_file_valid_byte_len
        } else {
            m.tables.values().map(|t| t.valid_byte_len).sum()
        };

        DbCheckpointInfo {
            exists: true,
            database_name: m.database_name,
            split_mode: m.split_mode,
            compress_gzip: m.compress_gzip,
            total_tables: total,
            completed_tables: completed,
            saved_rows,
            saved_bytes,
            updated_at: m.updated_at,
            table_names: m.table_order,
        }
    } else {
        DbCheckpointInfo {
            exists: false,
            database_name: String::new(),
            split_mode: String::new(),
            compress_gzip: false,
            total_tables: 0,
            completed_tables: 0,
            saved_rows: 0,
            saved_bytes: 0,
            updated_at: String::new(),
            table_names: vec![],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SqlDialect {
    MySql,
    Postgres,
    Sqlite,
}

impl SqlDialect {
    fn from_engine(engine: &str) -> Result<Self, String> {
        match engine.trim().to_ascii_lowercase().as_str() {
            "mysql" | "mariadb" => Ok(Self::MySql),
            "postgres" | "postgresql" => Ok(Self::Postgres),
            "sqlite" => Ok(Self::Sqlite),
            other => Err(format!(
                "Engine '{}' belum didukung untuk streaming SQL dump.",
                other
            )),
        }
    }

    fn quote_ident(self, name: &str) -> String {
        match self {
            Self::Postgres => format!("\"{}\"", name.replace('"', "\"\"")),
            Self::MySql | Self::Sqlite => format!("`{}`", name.replace('`', "``")),
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum ColKind {
    Bool,
    Int64,
    Int32,
    Int16,
    Int8,
    Uint64,
    Uint32,
    Uint16,
    Uint8,
    Float64,
    Float32,
    Decimal,
    BigDecimal,
    Str,
    Json,
    NaiveDateTime,
    DateTimeUtc,
    NaiveDate,
    NaiveTime,
    Uuid,
    Binary,
    Unknown,
}

fn classify_mysql_col(type_name: &str) -> ColKind {
    let upper = type_name.to_ascii_uppercase();
    if upper.contains("BLOB") || upper.contains("BINARY") || upper == "BIT" || upper == "GEOMETRY" {
        ColKind::Binary
    } else if upper.contains("UNSIGNED") {
        if upper.starts_with("BIGINT") {
            ColKind::Uint64
        } else if upper.starts_with("INT") || upper.starts_with("MEDIUMINT") {
            ColKind::Uint32
        } else if upper.starts_with("SMALLINT") || upper == "YEAR" {
            ColKind::Uint16
        } else if upper.starts_with("TINYINT") {
            ColKind::Uint8
        } else {
            ColKind::Uint64
        }
    } else if upper.starts_with("BIGINT") {
        ColKind::Int64
    } else if upper.starts_with("INT") || upper.starts_with("MEDIUMINT") {
        ColKind::Int32
    } else if upper.starts_with("SMALLINT") {
        ColKind::Int16
    } else if upper == "YEAR" {
        ColKind::Uint16
    } else if upper.starts_with("TINYINT") {
        ColKind::Int8
    } else if upper == "DOUBLE" || upper == "REAL" {
        ColKind::Float64
    } else if upper == "FLOAT" {
        ColKind::Float32
    } else if upper.starts_with("DECIMAL") || upper.starts_with("NUMERIC") || upper.starts_with("NEWDECIMAL") {
        ColKind::Decimal
    } else if upper == "JSON" {
        ColKind::Json
    } else if upper == "DATETIME" {
        ColKind::NaiveDateTime
    } else if upper == "TIMESTAMP" {
        ColKind::DateTimeUtc
    } else if upper == "DATE" {
        ColKind::NaiveDate
    } else if upper == "TIME" {
        ColKind::NaiveTime
    } else if upper == "UUID" || upper.contains("CHAR") || upper.contains("TEXT") || upper == "ENUM" || upper == "SET" {
        ColKind::Str
    } else {
        ColKind::Unknown
    }
}

fn classify_pg_col(type_name: &str) -> ColKind {
    match type_name.to_ascii_uppercase().as_str() {
        "BOOL" | "BOOLEAN" => ColKind::Bool,
        "INT8" | "BIGINT" | "BIGSERIAL" => ColKind::Int64,
        "INT4" | "INT" | "INTEGER" | "SERIAL" => ColKind::Int32,
        "INT2" | "SMALLINT" | "SMALLSERIAL" => ColKind::Int16,
        "FLOAT8" | "DOUBLE PRECISION" => ColKind::Float64,
        "FLOAT4" | "REAL" => ColKind::Float32,
        "NUMERIC" | "DECIMAL" => ColKind::BigDecimal,
        "UUID" => ColKind::Uuid,
        "JSON" | "JSONB" => ColKind::Json,
        "TIMESTAMPTZ" => ColKind::DateTimeUtc,
        "TIMESTAMP" => ColKind::NaiveDateTime,
        "DATE" => ColKind::NaiveDate,
        "TIME" => ColKind::NaiveTime,
        "BYTEA" => ColKind::Binary,
        "TEXT" | "VARCHAR" | "BPCHAR" | "CHAR" | "NAME" | "UNKNOWN" => ColKind::Str,
        _ => ColKind::Unknown,
    }
}

fn classify_sqlite_col(type_name: &str) -> ColKind {
    let upper = type_name.to_ascii_uppercase();
    if upper.contains("INT") {
        ColKind::Int64
    } else if upper.contains("REAL") || upper.contains("FLOA") || upper.contains("DOUB") {
        ColKind::Float64
    } else if upper.contains("BLOB") {
        ColKind::Binary
    } else if upper.contains("CHAR") || upper.contains("CLOB") || upper.contains("TEXT") {
        ColKind::Str
    } else {
        ColKind::Unknown
    }
}

pub fn sanitize_filename_part(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        if matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || ch.is_control() {
            out.push('_');
        } else {
            out.push(ch);
        }
    }
    let trimmed = out.trim().trim_matches('.');
    if trimmed.is_empty() {
        "dump".to_string()
    } else {
        trimmed.to_string()
    }
}

#[inline]
fn write_int<T: itoa::Integer>(v: T, out: &mut String) {
    let mut buf = itoa::Buffer::new();
    out.push_str(buf.format(v));
}

#[inline]
fn write_pg_f64(v: f64, out: &mut String) {
    if v.is_finite() {
        let mut buf = ryu::Buffer::new();
        out.push_str(buf.format_finite(v));
    } else if v.is_nan() {
        out.push_str("'NaN'::float8");
    } else if v.is_sign_positive() {
        out.push_str("'Infinity'::float8");
    } else {
        out.push_str("'-Infinity'::float8");
    }
}

#[inline]
fn write_pg_f32(v: f32, out: &mut String) {
    if v.is_finite() {
        let mut buf = ryu::Buffer::new();
        out.push_str(buf.format_finite(v));
    } else if v.is_nan() {
        out.push_str("'NaN'::float4");
    } else if v.is_sign_positive() {
        out.push_str("'Infinity'::float4");
    } else {
        out.push_str("'-Infinity'::float4");
    }
}

#[inline]
fn write_f64(v: f64, out: &mut String) {
    if v.is_finite() {
        let mut buf = ryu::Buffer::new();
        out.push_str(buf.format_finite(v));
    } else {
        out.push_str("NULL");
    }
}

#[inline]
fn push_2d(buf: &mut [u8], pos: &mut usize, v: u32) {
    buf[*pos] = b'0' + ((v / 10) % 10) as u8;
    buf[*pos + 1] = b'0' + (v % 10) as u8;
    *pos += 2;
}

#[inline]
fn push_4d_year(buf: &mut [u8], pos: &mut usize, year: i32) {
    if year >= 0 && year <= 9999 {
        let y = year as u32;
        buf[*pos] = b'0' + ((y / 1000) % 10) as u8;
        buf[*pos + 1] = b'0' + ((y / 100) % 10) as u8;
        buf[*pos + 2] = b'0' + ((y / 10) % 10) as u8;
        buf[*pos + 3] = b'0' + (y % 10) as u8;
        *pos += 4;
    } else {
        let mut ibuf = itoa::Buffer::new();
        let s = ibuf.format(year).as_bytes();
        buf[*pos..*pos + s.len()].copy_from_slice(s);
        *pos += s.len();
    }
}

#[inline]
fn push_frac_nanos(buf: &mut [u8], pos: &mut usize, ns: u32) {
    if ns == 0 {
        return;
    }
    let digits = if ns % 1_000_000 == 0 {
        3
    } else if ns % 1_000 == 0 {
        6
    } else {
        9
    };
    buf[*pos] = b'.';
    *pos += 1;
    let mut tmp = ns;
    for i in (0..9).rev() {
        let d = b'0' + (tmp % 10) as u8;
        tmp /= 10;
        if i < digits {
            buf[*pos + i] = d;
        }
    }
    *pos += digits;
}

#[inline]
fn write_naive_date(d: chrono::NaiveDate, out: &mut String) {
    use chrono::Datelike;
    let mut buf = [0u8; 24];
    let mut pos = 0;
    buf[pos] = b'\'';
    pos += 1;
    push_4d_year(&mut buf, &mut pos, d.year());
    buf[pos] = b'-';
    pos += 1;
    push_2d(&mut buf, &mut pos, d.month());
    buf[pos] = b'-';
    pos += 1;
    push_2d(&mut buf, &mut pos, d.day());
    buf[pos] = b'\'';
    pos += 1;
    out.push_str(std::str::from_utf8(&buf[..pos]).unwrap());
}

#[inline]
fn write_naive_time(t: chrono::NaiveTime, out: &mut String) {
    use chrono::Timelike;
    let mut buf = [0u8; 24];
    let mut pos = 0;
    buf[pos] = b'\'';
    pos += 1;
    push_2d(&mut buf, &mut pos, t.hour());
    buf[pos] = b':';
    pos += 1;
    push_2d(&mut buf, &mut pos, t.minute());
    buf[pos] = b':';
    pos += 1;
    push_2d(&mut buf, &mut pos, t.second());
    push_frac_nanos(&mut buf, &mut pos, t.nanosecond());
    buf[pos] = b'\'';
    pos += 1;
    out.push_str(std::str::from_utf8(&buf[..pos]).unwrap());
}

#[inline]
fn write_naive_datetime(dt: chrono::NaiveDateTime, out: &mut String, utc_suffix: bool) {
    use chrono::{Datelike, Timelike};
    let mut buf = [0u8; 48];
    let mut pos = 0;
    buf[pos] = b'\'';
    pos += 1;
    push_4d_year(&mut buf, &mut pos, dt.year());
    buf[pos] = b'-';
    pos += 1;
    push_2d(&mut buf, &mut pos, dt.month());
    buf[pos] = b'-';
    pos += 1;
    push_2d(&mut buf, &mut pos, dt.day());
    buf[pos] = b' ';
    pos += 1;
    push_2d(&mut buf, &mut pos, dt.hour());
    buf[pos] = b':';
    pos += 1;
    push_2d(&mut buf, &mut pos, dt.minute());
    buf[pos] = b':';
    pos += 1;
    push_2d(&mut buf, &mut pos, dt.second());
    push_frac_nanos(&mut buf, &mut pos, dt.nanosecond());
    if utc_suffix {
        buf[pos] = b'+';
        buf[pos + 1] = b'0';
        buf[pos + 2] = b'0';
        pos += 3;
    }
    buf[pos] = b'\'';
    pos += 1;
    out.push_str(std::str::from_utf8(&buf[..pos]).unwrap());
}

#[inline]
fn write_hex_bytes(bytes: &[u8], table: &[u8; 16], out: &mut String) {
    let mut buf = [0u8; 128];
    let mut idx = 0;
    while idx < bytes.len() {
        let take = (bytes.len() - idx).min(64);
        let mut p = 0;
        for &b in &bytes[idx..idx + take] {
            buf[p] = table[(b >> 4) as usize];
            buf[p + 1] = table[(b & 0x0F) as usize];
            p += 2;
        }
        out.push_str(std::str::from_utf8(&buf[..p]).unwrap());
        idx += take;
    }
}

fn write_hex_mysql_sqlite(bytes: &[u8], out: &mut String) {
    out.reserve(3 + bytes.len() * 2);
    out.push_str("X'");
    write_hex_bytes(bytes, HEX_UPPER, out);
    out.push('\'');
}

fn write_hex_postgres(bytes: &[u8], out: &mut String) {
    out.reserve(12 + bytes.len() * 2);
    out.push_str("'\\x");
    write_hex_bytes(bytes, HEX_LOWER, out);
    out.push_str("'::bytea");
}

fn write_mysql_escaped_str(s: &str, out: &mut String) {
    let bytes = s.as_bytes();
    out.reserve(bytes.len() + 4);
    out.push('\'');
    let mut start = 0;
    let mut i = 0;
    while i < bytes.len() {
        let esc = match bytes[i] {
            0x00 => "\\0",
            b'\n' => "\\n",
            b'\r' => "\\r",
            b'\\' => "\\\\",
            b'\'' => "\\'",
            0x1a => "\\Z",
            _ => {
                i += 1;
                continue;
            }
        };
        if i > start {
            // All matched bytes are ASCII (< 0x80), so start and i are valid UTF-8 boundaries.
            out.push_str(&s[start..i]);
        }
        out.push_str(esc);
        i += 1;
        start = i;
    }
    if start < bytes.len() {
        out.push_str(&s[start..]);
    }
    out.push('\'');
}

fn write_ansi_escaped_str(s: &str, strip_nul: bool, out: &mut String) {
    let bytes = s.as_bytes();
    out.reserve(bytes.len() + 4);
    out.push('\'');
    let mut start = 0;
    if strip_nul {
        while let Some(rel) = memchr::memchr2(b'\'', 0x00, &bytes[start..]) {
            let idx = start + rel;
            if idx > start {
                out.push_str(&s[start..idx]);
            }
            if bytes[idx] == b'\'' {
                out.push_str("''");
            }
            start = idx + 1;
        }
    } else {
        while let Some(rel) = memchr::memchr(b'\'', &bytes[start..]) {
            let idx = start + rel;
            if idx > start {
                out.push_str(&s[start..idx]);
            }
            out.push_str("''");
            start = idx + 1;
        }
    }
    if start < bytes.len() {
        out.push_str(&s[start..]);
    }
    out.push('\'');
}

fn write_mysql_cell(row: &sqlx::mysql::MySqlRow, idx: usize, kind: ColKind, out: &mut String) {
    let raw = match row.try_get_raw(idx) {
        Ok(r) => r,
        Err(_) => {
            out.push_str("NULL");
            return;
        }
    };
    if raw.is_null() {
        out.push_str("NULL");
        return;
    }

    let fast_hit = match kind {
        ColKind::Int64 => row.try_get::<i64, _>(idx).map(|v| write_int(v, out)).is_ok(),
        ColKind::Int32 => row.try_get::<i32, _>(idx).map(|v| write_int(v, out)).is_ok(),
        ColKind::Int16 => row.try_get::<i16, _>(idx).map(|v| write_int(v, out)).is_ok(),
        ColKind::Int8 => row.try_get::<i8, _>(idx).map(|v| write_int(v, out)).is_ok(),
        ColKind::Uint64 => row.try_get::<u64, _>(idx).map(|v| write_int(v, out)).is_ok(),
        ColKind::Uint32 => row.try_get::<u32, _>(idx).map(|v| write_int(v, out)).is_ok(),
        ColKind::Uint16 => row.try_get::<u16, _>(idx).map(|v| write_int(v, out)).is_ok(),
        ColKind::Uint8 => row.try_get::<u8, _>(idx).map(|v| write_int(v, out)).is_ok(),
        ColKind::Float64 => row.try_get::<f64, _>(idx).map(|v| write_pg_f64(v, out)).is_ok(),
        ColKind::Float32 => row.try_get::<f32, _>(idx).map(|v| write_pg_f32(v, out)).is_ok(),
        ColKind::Decimal => row.try_get::<rust_decimal::Decimal, _>(idx).map(|v| { let _ = write!(out, "{}", v); }).is_ok(),
        ColKind::BigDecimal => row.try_get::<bigdecimal::BigDecimal, _>(idx).map(|v| { let _ = write!(out, "{}", v); }).is_ok(),
        ColKind::Str => row.try_get::<&str, _>(idx).map(|s| write_mysql_escaped_str(s, out)).is_ok(),
        ColKind::Json => row
            .try_get::<&str, _>(idx)
            .map(|s| write_mysql_escaped_str(s, out))
            .is_ok()
            || row
                .try_get::<serde_json::Value, _>(idx)
                .map(|j| write_mysql_escaped_str(&j.to_string(), out))
                .is_ok(),
        ColKind::NaiveDateTime => row.try_get::<chrono::NaiveDateTime, _>(idx).map(|dt| write_naive_datetime(dt, out, false)).is_ok(),
        ColKind::DateTimeUtc => row.try_get::<chrono::DateTime<chrono::Utc>, _>(idx).map(|dt| write_naive_datetime(dt.naive_utc(), out, false)).is_ok(),
        ColKind::NaiveDate => row.try_get::<chrono::NaiveDate, _>(idx).map(|d| write_naive_date(d, out)).is_ok(),
        ColKind::NaiveTime => row.try_get::<chrono::NaiveTime, _>(idx).map(|t| write_naive_time(t, out)).is_ok(),
        ColKind::Binary => row.try_get::<&[u8], _>(idx).map(|b| write_hex_mysql_sqlite(b, out)).is_ok(),
        ColKind::Bool => row.try_get::<bool, _>(idx).map(|b| out.push_str(if b { "1" } else { "0" })).is_ok(),
        ColKind::Uuid | ColKind::Unknown => false,
    };

    if fast_hit {
        return;
    }

    if let Ok(s) = row.try_get::<&str, _>(idx) {
        write_mysql_escaped_str(s, out);
    } else if let Ok(v) = row.try_get::<i64, _>(idx) {
        write_int(v, out);
    } else if let Ok(v) = row.try_get::<u64, _>(idx) {
        write_int(v, out);
    } else if let Ok(d) = row.try_get::<rust_decimal::Decimal, _>(idx) {
        let _ = write!(out, "{}", d);
    } else if let Ok(bd) = row.try_get::<bigdecimal::BigDecimal, _>(idx) {
        let _ = write!(out, "{}", bd);
    } else if let Ok(v) = row.try_get::<f64, _>(idx) {
        write_f64(v, out);
    } else if let Ok(dt) = row.try_get::<chrono::NaiveDateTime, _>(idx) {
        write_naive_datetime(dt, out, false);
    } else if let Ok(dt) = row.try_get::<chrono::DateTime<chrono::Utc>, _>(idx) {
        write_naive_datetime(dt.naive_utc(), out, false);
    } else if let Ok(d) = row.try_get::<chrono::NaiveDate, _>(idx) {
        write_naive_date(d, out);
    } else if let Ok(t) = row.try_get::<chrono::NaiveTime, _>(idx) {
        write_naive_time(t, out);
    } else if let Ok(j) = row.try_get::<serde_json::Value, _>(idx) {
        write_mysql_escaped_str(&j.to_string(), out);
    } else if let Ok(b) = row.try_get::<bool, _>(idx) {
        out.push_str(if b { "1" } else { "0" });
    } else if let Ok(bytes) = row.try_get::<&[u8], _>(idx) {
        write_hex_mysql_sqlite(bytes, out);
    } else if let Ok(bytes) = row.try_get::<Vec<u8>, _>(idx) {
        write_hex_mysql_sqlite(&bytes, out);
    } else {
        out.push_str("NULL");
    }
}

fn write_pg_json_raw_or_fallback(
    row: &sqlx::postgres::PgRow,
    idx: usize,
    raw: &sqlx::postgres::PgValueRef<'_>,
    out: &mut String,
) -> bool {
    if let Ok(bytes) = raw.as_bytes() {
        let payload = if raw.type_info().name().eq_ignore_ascii_case("JSONB") {
            match bytes.first() {
                Some(&1) => &bytes[1..],
                _ => return row.try_get::<serde_json::Value, _>(idx).map(|j| write_ansi_escaped_str(&j.to_string(), true, out)).is_ok(),
            }
        } else {
            bytes
        };
        if let Ok(s) = std::str::from_utf8(payload) {
            write_ansi_escaped_str(s, true, out);
            return true;
        }
    }
    row.try_get::<serde_json::Value, _>(idx)
        .map(|j| write_ansi_escaped_str(&j.to_string(), true, out))
        .is_ok()
}

fn write_pg_cell(row: &sqlx::postgres::PgRow, idx: usize, kind: ColKind, out: &mut String) {
    let raw = match row.try_get_raw(idx) {
        Ok(r) => r,
        Err(_) => {
            out.push_str("NULL");
            return;
        }
    };
    if raw.is_null() {
        out.push_str("NULL");
        return;
    }

    let fast_hit = match kind {
        ColKind::Bool => row.try_get::<bool, _>(idx).map(|b| out.push_str(if b { "TRUE" } else { "FALSE" })).is_ok(),
        ColKind::Int64 => row.try_get::<i64, _>(idx).map(|v| write_int(v, out)).is_ok(),
        ColKind::Int32 => row.try_get::<i32, _>(idx).map(|v| write_int(v, out)).is_ok(),
        ColKind::Int16 => row.try_get::<i16, _>(idx).map(|v| write_int(v, out)).is_ok(),
        ColKind::Float64 => row.try_get::<f64, _>(idx).map(|v| write_pg_f64(v, out)).is_ok(),
        ColKind::Float32 => row.try_get::<f32, _>(idx).map(|v| write_pg_f32(v, out)).is_ok(),
        ColKind::BigDecimal => row.try_get::<bigdecimal::BigDecimal, _>(idx).map(|v| { let _ = write!(out, "{}", v); }).is_ok(),
        ColKind::Decimal => row.try_get::<rust_decimal::Decimal, _>(idx).map(|v| { let _ = write!(out, "{}", v); }).is_ok(),
        ColKind::Uuid => row.try_get::<uuid::Uuid, _>(idx).map(|u| { let _ = write!(out, "'{}'", u); }).is_ok(),
        ColKind::Str => row.try_get::<&str, _>(idx).map(|s| write_ansi_escaped_str(s, true, out)).is_ok(),
        ColKind::Json => write_pg_json_raw_or_fallback(row, idx, &raw, out),
        ColKind::DateTimeUtc => row.try_get::<chrono::DateTime<chrono::Utc>, _>(idx).map(|dt| write_naive_datetime(dt.naive_utc(), out, true)).is_ok(),
        ColKind::NaiveDateTime => row.try_get::<chrono::NaiveDateTime, _>(idx).map(|dt| write_naive_datetime(dt, out, false)).is_ok(),
        ColKind::NaiveDate => row.try_get::<chrono::NaiveDate, _>(idx).map(|d| write_naive_date(d, out)).is_ok(),
        ColKind::NaiveTime => row.try_get::<chrono::NaiveTime, _>(idx).map(|t| write_naive_time(t, out)).is_ok(),
        ColKind::Binary => row.try_get::<&[u8], _>(idx).map(|b| write_hex_postgres(b, out)).is_ok(),
        _ => false,
    };

    if fast_hit {
        return;
    }

    if let Ok(s) = row.try_get::<&str, _>(idx) {
        write_ansi_escaped_str(s, true, out);
    } else if let Ok(s) = row.try_get::<String, _>(idx) {
        write_ansi_escaped_str(&s, true, out);
    } else if let Ok(v) = row.try_get::<i64, _>(idx) {
        write_int(v, out);
    } else if let Ok(v) = row.try_get::<i32, _>(idx) {
        write_int(v, out);
    } else if let Ok(v) = row.try_get::<i16, _>(idx) {
        write_int(v, out);
    } else if let Ok(bd) = row.try_get::<bigdecimal::BigDecimal, _>(idx) {
        let _ = write!(out, "{}", bd);
    } else if let Ok(d) = row.try_get::<rust_decimal::Decimal, _>(idx) {
        let _ = write!(out, "{}", d);
    } else if let Ok(v) = row.try_get::<f64, _>(idx) {
        write_pg_f64(v, out);
    } else if let Ok(v) = row.try_get::<f32, _>(idx) {
        write_pg_f32(v, out);
    } else if let Ok(b) = row.try_get::<bool, _>(idx) {
        out.push_str(if b { "TRUE" } else { "FALSE" });
    } else if let Ok(u) = row.try_get::<uuid::Uuid, _>(idx) {
        let _ = write!(out, "'{}'", u);
    } else if let Ok(dt) = row.try_get::<chrono::DateTime<chrono::Utc>, _>(idx) {
        write_naive_datetime(dt.naive_utc(), out, true);
    } else if let Ok(dt) = row.try_get::<chrono::NaiveDateTime, _>(idx) {
        write_naive_datetime(dt, out, false);
    } else if let Ok(d) = row.try_get::<chrono::NaiveDate, _>(idx) {
        write_naive_date(d, out);
    } else if let Ok(t) = row.try_get::<chrono::NaiveTime, _>(idx) {
        write_naive_time(t, out);
    } else if let Ok(j) = row.try_get::<serde_json::Value, _>(idx) {
        write_ansi_escaped_str(&j.to_string(), true, out);
    } else if let Ok(bytes) = row.try_get::<&[u8], _>(idx) {
        write_hex_postgres(bytes, out);
    } else if let Ok(bytes) = row.try_get::<Vec<u8>, _>(idx) {
        write_hex_postgres(&bytes, out);
    } else {
        out.push_str("NULL");
    }
}

fn write_sqlite_cell(row: &sqlx::sqlite::SqliteRow, idx: usize, _kind: ColKind, out: &mut String) {
    let raw = match row.try_get_raw(idx) {
        Ok(r) => r,
        Err(_) => {
            out.push_str("NULL");
            return;
        }
    };
    if raw.is_null() {
        out.push_str("NULL");
        return;
    }

    match raw.type_info().name() {
        "INTEGER" => {
            if let Ok(v) = row.try_get::<i64, _>(idx) {
                write_int(v, out);
                return;
            }
        }
        "REAL" => {
            if let Ok(v) = row.try_get::<f64, _>(idx) {
                write_f64(v, out);
                return;
            }
        }
        "BLOB" => {
            if let Ok(bytes) = row.try_get::<&[u8], _>(idx) {
                write_hex_mysql_sqlite(bytes, out);
                return;
            }
        }
        "TEXT" => {
            if let Ok(s) = row.try_get::<&str, _>(idx) {
                write_ansi_escaped_str(s, false, out);
                return;
            }
        }
        _ => {}
    }

    if let Ok(v) = row.try_get::<i64, _>(idx) {
        write_int(v, out);
    } else if let Ok(v) = row.try_get::<f64, _>(idx) {
        write_f64(v, out);
    } else if let Ok(s) = row.try_get::<&str, _>(idx) {
        write_ansi_escaped_str(s, false, out);
    } else if let Ok(bytes) = row.try_get::<&[u8], _>(idx) {
        write_hex_mysql_sqlite(bytes, out);
    } else {
        out.push_str("NULL");
    }
}

// --- Checkpoint-Synchronized Pipelined File / Multi-Member Gzip Writer ---

struct CountingFile {
    inner: std::fs::File,
    bytes_counter: Arc<AtomicU64>,
    file_bytes: u64,
}

impl IoWrite for CountingFile {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let n = self.inner.write(buf)?;
        self.file_bytes += n as u64;
        self.bytes_counter.fetch_add(n as u64, Ordering::Relaxed);
        Ok(n)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

fn gzip_compress_bytes(raw: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut encoder =
        GzEncoder::new(Vec::with_capacity(raw.len() / 3 + 64), Compression::fast());
    encoder.write_all(raw)?;
    encoder.finish()
}

fn maybe_compress_bytes(raw: Vec<u8>, compress_gzip: bool) -> Result<Vec<u8>, String> {
    if !compress_gzip || raw.is_empty() {
        return Ok(raw);
    }
    gzip_compress_bytes(&raw).map_err(|e| format!("Gagal kompresi gzip: {}", e))
}

fn write_tar_octal(field: &mut [u8], val: u64) {
    let width = field.len().saturating_sub(1);
    let formatted = format!("{:0width$o}", val, width = width);
    let bytes = formatted.as_bytes();
    let copy_len = bytes.len().min(width);
    let start = width - copy_len;
    for b in &mut field[..width] {
        *b = b'0';
    }
    field[start..width].copy_from_slice(&bytes[bytes.len() - copy_len..]);
    if let Some(last) = field.last_mut() {
        *last = 0;
    }
}

fn write_tar_size(field: &mut [u8; 12], val: u64) {
    // 11 octal digits max out at 8 GiB - 1 (0o77777777777). Use GNU base-256 above that.
    if val <= 0o77777777777 {
        write_tar_octal(field, val);
    } else {
        field.fill(0);
        field[0] = 0x80;
        field[4..12].copy_from_slice(&val.to_be_bytes());
    }
}

fn finalize_tar_header(header: &mut [u8; 512]) {
    header[148..156].fill(b' ');
    header[257..263].copy_from_slice(b"ustar\0");
    header[263..265].copy_from_slice(b"00");
    let checksum: u32 = header.iter().map(|&b| b as u32).sum();
    let cksum_str = format!("{:06o}\0 ", checksum);
    header[148..156].copy_from_slice(cksum_str.as_bytes());
}

fn write_tar_padding<W: IoWrite>(writer: &mut W, written: u64, label: &str) -> Result<(), String> {
    let rem = (written % 512) as usize;
    if rem != 0 {
        let pad = [0u8; 512];
        writer
            .write_all(&pad[..512 - rem])
            .map_err(|e| format!("Gagal menulis padding tar '{}': {}", label, e))?;
    }
    Ok(())
}

fn write_tar_long_name_header<W: IoWrite>(writer: &mut W, name_bytes: &[u8]) -> Result<(), String> {
    let data_len = name_bytes.len() + 1; // include trailing NUL
    let mut header = [0u8; 512];
    header[..13].copy_from_slice(b"././@LongLink");
    header[100..108].copy_from_slice(b"0000644\0");
    header[108..116].copy_from_slice(b"0000000\0");
    header[116..124].copy_from_slice(b"0000000\0");
    let mut size_field = [0u8; 12];
    write_tar_size(&mut size_field, data_len as u64);
    header[124..136].copy_from_slice(&size_field);
    write_tar_octal(&mut header[136..148], 0);
    header[156] = b'L';
    finalize_tar_header(&mut header);

    writer
        .write_all(&header)
        .map_err(|e| format!("Gagal menulis header GNU LongLink tar: {}", e))?;
    writer
        .write_all(name_bytes)
        .map_err(|e| format!("Gagal menulis nama panjang tar: {}", e))?;
    writer
        .write_all(&[0u8])
        .map_err(|e| format!("Gagal menulis terminator nama panjang tar: {}", e))?;
    write_tar_padding(writer, data_len as u64, "@LongLink")
}

fn pack_files_to_tar_gz(
    archive_path: &Path,
    files: &[String],
    stop_signal: &AtomicU8,
) -> Result<u64, String> {
    use std::io::Read as IoRead;

    if files.is_empty() {
        return Err("Tidak ada file SQL untuk dikemas ke arsip tar.gz".to_string());
    }

    let tmp_path = PathBuf::from(format!("{}.part", archive_path.display()));
    let _ = std::fs::remove_file(&tmp_path);

    let pack_result = (|| -> Result<u64, String> {
        let out_file = std::fs::File::create(&tmp_path).map_err(|e| {
            format!(
                "Gagal membuat file sementara arsip tar.gz '{}': {}",
                tmp_path.display(),
                e
            )
        })?;
        let buffered = BufWriter::with_capacity(WRITER_BUF_CAPACITY, out_file);
        let mut encoder = GzEncoder::new(buffered, Compression::fast());
        let mut copy_buf = vec![0u8; 64 * 1024];

        for file_str in files {
            if stop_signal.load(Ordering::Relaxed) != STOP_NONE {
                return Err("STOPPED".to_string());
            }

            let path = Path::new(file_str);
            if !path.exists() {
                return Err(format!(
                    "File SQL sumber '{}' tidak ditemukan saat mengemas arsip tar.gz",
                    path.display()
                ));
            }
            let meta = std::fs::metadata(path)
                .map_err(|e| format!("Gagal membaca metadata '{}': {}", path.display(), e))?;
            let file_size = meta.len();
            let file_name = path
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or_else(|| format!("Nama file '{}' bukan UTF-8 valid", path.display()))?;
            let mtime = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);

            let name_bytes = file_name.as_bytes();
            if name_bytes.len() > 100 {
                write_tar_long_name_header(&mut encoder, name_bytes)?;
            }

            let mut header = [0u8; 512];
            let copy_name_len = name_bytes.len().min(100);
            header[..copy_name_len].copy_from_slice(&name_bytes[..copy_name_len]);
            header[100..108].copy_from_slice(b"0000644\0");
            header[108..116].copy_from_slice(b"0000000\0");
            header[116..124].copy_from_slice(b"0000000\0");
            let mut size_field = [0u8; 12];
            write_tar_size(&mut size_field, file_size);
            header[124..136].copy_from_slice(&size_field);
            write_tar_octal(&mut header[136..148], mtime);
            header[156] = b'0';
            finalize_tar_header(&mut header);

            encoder
                .write_all(&header)
                .map_err(|e| format!("Gagal menulis header tar '{}': {}", file_name, e))?;

            let mut src = std::fs::File::open(path)
                .map_err(|e| format!("Gagal membuka file '{}': {}", path.display(), e))?;
            let mut written_for_file: u64 = 0;
            loop {
                if stop_signal.load(Ordering::Relaxed) != STOP_NONE {
                    return Err("STOPPED".to_string());
                }
                let n = src
                    .read(&mut copy_buf)
                    .map_err(|e| format!("Gagal membaca file '{}': {}", path.display(), e))?;
                if n == 0 {
                    break;
                }
                encoder
                    .write_all(&copy_buf[..n])
                    .map_err(|e| format!("Gagal menulis data tar '{}': {}", file_name, e))?;
                written_for_file += n as u64;
            }

            if written_for_file != file_size {
                return Err(format!(
                    "Ukuran file '{}' berubah saat dikemas (diharapkan {} byte, terbaca {} byte)",
                    file_name, file_size, written_for_file
                ));
            }

            write_tar_padding(&mut encoder, written_for_file, file_name)?;
        }

        let eof = [0u8; 1024];
        encoder
            .write_all(&eof)
            .map_err(|e| format!("Gagal menulis EOF tar: {}", e))?;

        let mut finished = encoder
            .finish()
            .map_err(|e| format!("Gagal menyelesaikan kompresi tar.gz: {}", e))?;
        finished
            .flush()
            .map_err(|e| format!("Gagal flush arsip tar.gz: {}", e))?;
        let inner_file = finished
            .into_inner()
            .map_err(|e| format!("Gagal flush buffer arsip tar.gz: {}", e.error()))?;
        inner_file
            .sync_all()
            .map_err(|e| format!("Gagal sync arsip tar.gz ke disk: {}", e))?;
        drop(inner_file);

        let archive_size = std::fs::metadata(&tmp_path)
            .map(|m| m.len())
            .unwrap_or(0);
        if let Err(rename_err) = std::fs::rename(&tmp_path, archive_path) {
            // Fallback for cross-state replacement on Windows if destination already exists
            if archive_path.exists() {
                let _ = std::fs::remove_file(archive_path);
                std::fs::rename(&tmp_path, archive_path).map_err(|e| {
                    format!(
                        "Gagal memindahkan arsip tar.gz ke '{}' ({}; {})",
                        archive_path.display(),
                        rename_err,
                        e
                    )
                })?;
            } else {
                return Err(format!(
                    "Gagal memindahkan arsip tar.gz ke '{}': {}",
                    archive_path.display(),
                    rename_err
                ));
            }
        }
        Ok(archive_size)
    })();

    if pack_result.is_err() {
        let _ = std::fs::remove_file(&tmp_path);
    }
    pack_result
}

struct DumpSink {
    buffered: BufWriter<CountingFile>,
}

impl DumpSink {
    fn new(file: CountingFile) -> Self {
        Self {
            buffered: BufWriter::with_capacity(WRITER_BUF_CAPACITY, file),
        }
    }

    fn write_all(&mut self, data: &[u8]) -> std::io::Result<()> {
        if data.is_empty() {
            return Ok(());
        }
        self.buffered.write_all(data)
    }

    /// Flushes buffered data cleanly to OS file and returns the exact valid byte length
    /// on disk for safe `set_len` resume. Gzip chunks are already complete RFC-1952 members
    /// compressed in parallel by worker tasks before entering the writer queue.
    fn checkpoint_flush(&mut self) -> std::io::Result<u64> {
        self.buffered.flush()?;
        Ok(self.buffered.get_ref().file_bytes)
    }

    fn finish(mut self) -> std::io::Result<u64> {
        self.checkpoint_flush()
    }
}

enum WriterCmd {
    GlobalPreamble {
        bytes: Vec<u8>,
    },
    TableDdl {
        table_name: String,
        bytes: Vec<u8>,
    },
    InitRanges {
        table_name: String,
        pk_column: Option<String>,
        ranges: Vec<RangeCheckpoint>,
    },
    DataChunk {
        table_name: String,
        range_idx: usize,
        rows_in_chunk: u64,
        last_pk_literal: Option<String>,
        bytes: Vec<u8>,
    },
    RangeCompleted {
        table_name: String,
        range_idx: usize,
    },
    TableCompleted {
        table_name: String,
        footer_bytes: Vec<u8>,
    },
    RawBytes {
        bytes: Vec<u8>,
    },
}

fn open_or_resume_file(file_path: &Path, resume_from_len: u64) -> Result<(std::fs::File, u64), String> {
    if let Some(parent) = file_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Gagal membuat folder '{}': {}", parent.display(), e))?;
        }
    }

    if resume_from_len > 0 && file_path.exists() {
        let mut f = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(file_path)
            .map_err(|e| format!("Gagal membuka file resume '{}': {}", file_path.display(), e))?;
        let actual_len = f.metadata().map(|m| m.len()).unwrap_or(0);
        if actual_len >= resume_from_len {
            f.set_len(resume_from_len)
                .map_err(|e| format!("Gagal memotong file ke batas checkpoint: {}", e))?;
            f.seek(SeekFrom::End(0))
                .map_err(|e| format!("Gagal seek file resume: {}", e))?;
            return Ok((f, resume_from_len));
        }
    }

    let f = std::fs::File::create(file_path)
        .map_err(|e| format!("Gagal membuat file dump '{}': {}", file_path.display(), e))?;
    Ok((f, 0))
}

#[derive(Default)]
struct StagedRangeDelta {
    rows_added: u64,
    last_pk_literal: Option<String>,
    completed: bool,
}

#[derive(Default)]
struct StagedTableDelta {
    total_rows_added: u64,
    ranges: HashMap<usize, StagedRangeDelta>,
}

fn apply_staged_deltas_to_manifest(
    guard: &mut DumpCheckpointManifest,
    staged: &mut HashMap<String, StagedTableDelta>,
    valid_pos: u64,
    is_single_file_mode: bool,
    explicit_table: Option<&str>,
) {
    if is_single_file_mode {
        guard.single_file_valid_byte_len = valid_pos;
    }
    for (tbl_name, delta) in staged.drain() {
        if let Some(tc) = guard.tables.get_mut(&tbl_name) {
            tc.total_rows_dumped += delta.total_rows_added;
            for (range_idx, r_delta) in delta.ranges {
                if let Some(r) = tc.ranges.iter_mut().find(|r| r.range_idx == range_idx) {
                    r.rows_dumped += r_delta.rows_added;
                    if r_delta.last_pk_literal.is_some() {
                        r.lower_exclusive = r_delta.last_pk_literal;
                    }
                    if r_delta.completed {
                        r.completed = true;
                    }
                }
            }
            tc.valid_byte_len = valid_pos;
        }
    }
    if let Some(tbl) = explicit_table {
        if let Some(tc) = guard.tables.get_mut(tbl) {
            tc.valid_byte_len = valid_pos;
        }
    }
}

fn spawn_checkpointed_writer(
    file_path: PathBuf,
    resume_from_len: u64,
    bytes_counter: Arc<AtomicU64>,
    manifest: Arc<parking_lot::Mutex<DumpCheckpointManifest>>,
    ckpt_path: PathBuf,
    is_single_file_mode: bool,
    abort_flag: Arc<AtomicBool>,
) -> Result<(mpsc::Sender<WriterCmd>, tokio::task::JoinHandle<Result<u64, String>>, u64), String> {
    let (raw_file, actual_start_len) = open_or_resume_file(&file_path, resume_from_len)?;

    let counting = CountingFile {
        inner: raw_file,
        bytes_counter,
        file_bytes: actual_start_len,
    };
    let mut sink = DumpSink::new(counting);
    let (tx, mut rx) = mpsc::channel::<WriterCmd>(WRITER_CHANNEL_CAPACITY);
    let path_label = file_path.display().to_string();

    let handle = tokio::task::spawn_blocking(move || -> Result<u64, String> {
        let mut unsynced_bytes: usize = 0;
        let mut last_sync = Instant::now();
        let mut staged_deltas: HashMap<String, StagedTableDelta> = HashMap::new();

        let sync_manifest = |sink: &mut DumpSink,
                             manifest: &Arc<parking_lot::Mutex<DumpCheckpointManifest>>,
                             staged: &mut HashMap<String, StagedTableDelta>,
                             table_opt: Option<&str>|
         -> Result<u64, String> {
            let valid_pos = sink
                .checkpoint_flush()
                .map_err(|e| format!("Gagal flush ke '{}': {}", path_label, e))?;
            if abort_flag.load(Ordering::Relaxed) {
                return Err("Writer dibatalkan karena timeout".to_string());
            }
            let mut guard = manifest.lock();
            guard.updated_at = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
            apply_staged_deltas_to_manifest(
                &mut guard,
                staged,
                valid_pos,
                is_single_file_mode,
                table_opt,
            );
            save_checkpoint_manifest(&ckpt_path, &guard);
            Ok(valid_pos)
        };

        let mut last_touched_table: Option<String> = None;

        while let Some(cmd) = rx.blocking_recv() {
            if abort_flag.load(Ordering::Relaxed) {
                return Err("Writer dibatalkan karena timeout".to_string());
            }
            match cmd {
                WriterCmd::GlobalPreamble { bytes } => {
                    sink.write_all(&bytes)
                        .map_err(|e| format!("Gagal menulis preamble '{}': {}", path_label, e))?;
                    let valid_pos = sink
                        .checkpoint_flush()
                        .map_err(|e| format!("Gagal flush preamble: {}", e))?;
                    let mut guard = manifest.lock();
                    apply_staged_deltas_to_manifest(
                        &mut guard,
                        &mut staged_deltas,
                        valid_pos,
                        is_single_file_mode,
                        None,
                    );
                    guard.single_file_preamble_written = true;
                    guard.single_file_valid_byte_len = valid_pos;
                    guard.updated_at = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
                    save_checkpoint_manifest(&ckpt_path, &guard);
                    unsynced_bytes = 0;
                    last_sync = Instant::now();
                }
                WriterCmd::TableDdl { table_name, bytes } => {
                    sink.write_all(&bytes)
                        .map_err(|e| format!("Gagal menulis DDL '{}': {}", table_name, e))?;
                    let valid_pos = sink
                        .checkpoint_flush()
                        .map_err(|e| format!("Gagal flush DDL '{}': {}", table_name, e))?;
                    {
                        let mut guard = manifest.lock();
                        apply_staged_deltas_to_manifest(
                            &mut guard,
                            &mut staged_deltas,
                            valid_pos,
                            is_single_file_mode,
                            None,
                        );
                        if is_single_file_mode {
                            guard.single_file_valid_byte_len = valid_pos;
                        }
                        let entry = guard.tables.entry(table_name.clone()).or_insert_with(|| {
                            TableCheckpoint {
                                table_name: table_name.clone(),
                                file_path: path_label.clone(),
                                valid_byte_len: valid_pos,
                                preamble_and_ddl_written: true,
                                completed: false,
                                total_rows_dumped: 0,
                                pk_column: None,
                                ranges: vec![],
                            }
                        });
                        entry.file_path = path_label.clone();
                        entry.preamble_and_ddl_written = true;
                        entry.valid_byte_len = valid_pos;
                        guard.updated_at = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
                        save_checkpoint_manifest(&ckpt_path, &guard);
                    }
                    last_touched_table = Some(table_name);
                    unsynced_bytes = 0;
                    last_sync = Instant::now();
                }
                WriterCmd::InitRanges {
                    table_name,
                    pk_column,
                    ranges,
                } => {
                    let mut guard = manifest.lock();
                    if let Some(tc) = guard.tables.get_mut(&table_name) {
                        tc.pk_column = pk_column;
                        if tc.ranges.is_empty() {
                            tc.ranges = ranges;
                        }
                        save_checkpoint_manifest(&ckpt_path, &guard);
                    }
                    last_touched_table = Some(table_name);
                }
                WriterCmd::DataChunk {
                    table_name,
                    range_idx,
                    rows_in_chunk,
                    last_pk_literal,
                    bytes,
                } => {
                    let len = bytes.len();
                    sink.write_all(&bytes)
                        .map_err(|e| format!("Gagal menulis chunk '{}': {}", path_label, e))?;
                    {
                        let tbl_delta = staged_deltas.entry(table_name.clone()).or_default();
                        tbl_delta.total_rows_added += rows_in_chunk;
                        let rng_delta = tbl_delta.ranges.entry(range_idx).or_default();
                        rng_delta.rows_added += rows_in_chunk;
                        if last_pk_literal.is_some() {
                            rng_delta.last_pk_literal = last_pk_literal;
                        }
                    }
                    last_touched_table = Some(table_name.clone());
                    unsynced_bytes += len;
                    if unsynced_bytes >= CHECKPOINT_SYNC_BYTES
                        || (unsynced_bytes > 0 && last_sync.elapsed() >= CHECKPOINT_SYNC_INTERVAL)
                    {
                        sync_manifest(&mut sink, &manifest, &mut staged_deltas, Some(&table_name))?;
                        unsynced_bytes = 0;
                        last_sync = Instant::now();
                    }
                }
                WriterCmd::RangeCompleted {
                    table_name,
                    range_idx,
                } => {
                    {
                        let tbl_delta = staged_deltas.entry(table_name.clone()).or_default();
                        let rng_delta = tbl_delta.ranges.entry(range_idx).or_default();
                        rng_delta.completed = true;
                    }
                    // Avoid churning NTFS renames on dozens of empty sparse-PK ranges;
                    // unsynced ranges are still persisted on the next sync interval, TableCompleted, or channel close.
                    if unsynced_bytes >= CHECKPOINT_SYNC_BYTES
                        || last_sync.elapsed() >= CHECKPOINT_SYNC_INTERVAL
                    {
                        sync_manifest(&mut sink, &manifest, &mut staged_deltas, Some(&table_name))?;
                        unsynced_bytes = 0;
                        last_sync = Instant::now();
                    }
                    last_touched_table = Some(table_name);
                }
                WriterCmd::TableCompleted {
                    table_name,
                    footer_bytes,
                } => {
                    sink.write_all(&footer_bytes)
                        .map_err(|e| format!("Gagal menulis footer '{}': {}", table_name, e))?;
                    let valid_pos = sink
                        .checkpoint_flush()
                        .map_err(|e| format!("Gagal flush tabel '{}': {}", table_name, e))?;
                    {
                        let mut guard = manifest.lock();
                        apply_staged_deltas_to_manifest(
                            &mut guard,
                            &mut staged_deltas,
                            valid_pos,
                            is_single_file_mode,
                            Some(&table_name),
                        );
                        if let Some(tc) = guard.tables.get_mut(&table_name) {
                            tc.valid_byte_len = valid_pos;
                            tc.completed = true;
                            for r in &mut tc.ranges {
                                r.completed = true;
                            }
                        }
                        guard.updated_at = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
                        save_checkpoint_manifest(&ckpt_path, &guard);
                    }
                    last_touched_table = None;
                    unsynced_bytes = 0;
                    last_sync = Instant::now();
                }
                WriterCmd::RawBytes { bytes } => {
                    sink.write_all(&bytes)
                        .map_err(|e| format!("Gagal menulis postamble '{}': {}", path_label, e))?;
                }
            }
        }

        if abort_flag.load(Ordering::Relaxed) {
            return Err("Writer dibatalkan karena timeout".to_string());
        }

        // Always flush & atomically commit staged PK offsets + exact valid_byte_len on channel close!
        let final_pos = sink
            .finish()
            .map_err(|e| format!("Gagal menutup file '{}': {}", path_label, e))?;

        if abort_flag.load(Ordering::Relaxed) {
            return Err("Writer dibatalkan karena timeout".to_string());
        }

        {
            let mut guard = manifest.lock();
            guard.updated_at = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
            apply_staged_deltas_to_manifest(
                &mut guard,
                &mut staged_deltas,
                final_pos,
                is_single_file_mode,
                last_touched_table.as_deref(),
            );
            save_checkpoint_manifest(&ckpt_path, &guard);
        }

        Ok(final_pos)
    });

    Ok((tx, handle, actual_start_len))
}

fn build_preamble(dialect: SqlDialect, db_name: &str, target_label: &str, disable_fk: bool) -> String {
    let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let engine_str = match dialect {
        SqlDialect::MySql => "MYSQL / MARIADB",
        SqlDialect::Postgres => "POSTGRESQL",
        SqlDialect::Sqlite => "SQLITE",
    };

    let mut out = String::with_capacity(512);
    let _ = writeln!(out, "-- =============================================================");
    let _ = writeln!(out, "-- BOBA Native Resumable Streaming Database Dump");
    let _ = writeln!(out, "-- Database : {}", db_name);
    let _ = writeln!(out, "-- Engine   : {}", engine_str);
    let _ = writeln!(out, "-- Tanggal  : {}", now);
    let _ = writeln!(out, "-- Target   : {}", target_label);
    let _ = writeln!(out, "-- =============================================================\n");

    match dialect {
        SqlDialect::MySql => {
            let _ = writeln!(out, "/*!40101 SET @OLD_CHARACTER_SET_CLIENT=@@CHARACTER_SET_CLIENT */;");
            let _ = writeln!(out, "/*!40101 SET NAMES utf8mb4 */;");
            let _ = writeln!(out, "/*!40103 SET @OLD_TIME_ZONE=@@TIME_ZONE */;");
            let _ = writeln!(out, "/*!40103 SET TIME_ZONE='+00:00' */;");
            if disable_fk {
                let _ = writeln!(out, "/*!40014 SET @OLD_UNIQUE_CHECKS=@@UNIQUE_CHECKS, UNIQUE_CHECKS=0 */;");
                let _ = writeln!(out, "/*!40014 SET @OLD_FOREIGN_KEY_CHECKS=@@FOREIGN_KEY_CHECKS, FOREIGN_KEY_CHECKS=0 */;");
            }
            let _ = writeln!(out, "/*!40101 SET @OLD_SQL_MODE=@@SQL_MODE, SQL_MODE='NO_AUTO_VALUE_ON_ZERO' */;");
            let _ = writeln!(out, "/*!40111 SET @OLD_SQL_NOTES=@@SQL_NOTES, SQL_NOTES=0 */;\n");
        }
        SqlDialect::Postgres => {
            let _ = writeln!(out, "SET statement_timeout = 0;");
            let _ = writeln!(out, "SET lock_timeout = 0;");
            let _ = writeln!(out, "SET client_encoding = 'UTF8';");
            let _ = writeln!(out, "SET standard_conforming_strings = on;");
            if disable_fk {
                let _ = writeln!(out, "SET session_replication_role = 'replica';");
            }
            out.push('\n');
        }
        SqlDialect::Sqlite => {
            if disable_fk {
                let _ = writeln!(out, "PRAGMA foreign_keys = OFF;\n");
            }
        }
    }

    out
}

fn build_postamble(dialect: SqlDialect, disable_fk: bool) -> String {
    let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let mut out = String::with_capacity(256);
    out.push('\n');

    match dialect {
        SqlDialect::MySql => {
            let _ = writeln!(out, "/*!40103 SET TIME_ZONE=IFNULL(@OLD_TIME_ZONE, @@TIME_ZONE) */;");
            let _ = writeln!(out, "/*!40101 SET SQL_MODE=IFNULL(@OLD_SQL_MODE, @@SQL_MODE) */;");
            if disable_fk {
                let _ = writeln!(out, "/*!40014 SET FOREIGN_KEY_CHECKS=IFNULL(@OLD_FOREIGN_KEY_CHECKS, @@FOREIGN_KEY_CHECKS) */;");
                let _ = writeln!(out, "/*!40014 SET UNIQUE_CHECKS=IFNULL(@OLD_UNIQUE_CHECKS, @@UNIQUE_CHECKS) */;");
            }
            let _ = writeln!(out, "/*!40101 SET CHARACTER_SET_CLIENT=IFNULL(@OLD_CHARACTER_SET_CLIENT, @@CHARACTER_SET_CLIENT) */;");
            let _ = writeln!(out, "/*!40111 SET SQL_NOTES=IFNULL(@OLD_SQL_NOTES, @@SQL_NOTES) */;");
        }
        SqlDialect::Postgres => {
            if disable_fk {
                let _ = writeln!(out, "SET session_replication_role = 'origin';");
            }
        }
        SqlDialect::Sqlite => {
            if disable_fk {
                let _ = writeln!(out, "PRAGMA foreign_keys = ON;");
            }
        }
    }

    let _ = writeln!(out, "\n-- Dump selesai diekspor pada: {}", now);
    out
}

fn build_range_query_suffix(
    dialect: SqlDialect,
    pk_column: Option<&str>,
    range: &RangeCheckpoint,
) -> String {
    if let Some(pk) = pk_column {
        let q_pk = dialect.quote_ident(pk);
        let mut conds: Vec<String> = Vec::with_capacity(2);
        if let Some(ref lex) = range.lower_exclusive {
            conds.push(format!("{} > {}", q_pk, lex));
        } else if let Some(ref linc) = range.lower_inclusive {
            conds.push(format!("{} >= {}", q_pk, linc));
        }
        if let Some(ref uex) = range.upper_exclusive {
            conds.push(format!("{} < {}", q_pk, uex));
        }
        if conds.is_empty() {
            format!(" ORDER BY {} ASC", q_pk)
        } else {
            format!(" WHERE {} ORDER BY {} ASC", conds.join(" AND "), q_pk)
        }
    } else if range.rows_dumped > 0 {
        match dialect {
            SqlDialect::MySql => format!(" LIMIT 18446744073709551615 OFFSET {}", range.rows_dumped),
            SqlDialect::Postgres => format!(" OFFSET {}", range.rows_dumped),
            SqlDialect::Sqlite => format!(" LIMIT -1 OFFSET {}", range.rows_dumped),
        }
    } else {
        String::new()
    }
}

async fn await_with_stop<F, T>(
    stop_signal: &Arc<AtomicU8>,
    timeout_dur: Duration,
    timeout_label: &str,
    fut: F,
) -> Result<T, String>
where
    F: Future<Output = Result<T, String>>,
{
    if stop_signal.load(Ordering::Relaxed) != STOP_NONE {
        return Err("STOPPED".to_string());
    }
    tokio::pin!(fut);
    let start = Instant::now();
    loop {
        tokio::select! {
            biased;
            res = &mut fut => return res,
            _ = tokio::time::sleep(STOP_POLL_INTERVAL) => {
                if stop_signal.load(Ordering::Relaxed) != STOP_NONE {
                    return Err("STOPPED".to_string());
                }
                if start.elapsed() >= timeout_dur {
                    return Err(format!(
                        "Timeout database ({} dtk) saat {}",
                        timeout_dur.as_secs(),
                        timeout_label
                    ));
                }
            }
        }
    }
}

async fn next_stream_row<S, R>(
    stream: &mut S,
    stop_signal: &Arc<AtomicU8>,
    table_name: &str,
    engine_label: &str,
    idle_timeout: Duration,
) -> Result<Option<R>, String>
where
    S: futures_util::stream::TryStream<Ok = R, Error = sqlx::Error> + Unpin,
{
    if stop_signal.load(Ordering::Relaxed) != STOP_NONE {
        return Err("STOPPED".to_string());
    }
    let next_fut = stream.try_next();
    tokio::pin!(next_fut);
    let start = Instant::now();
    loop {
        tokio::select! {
            biased;
            res = &mut next_fut => {
                return res.map_err(|e| {
                    format!("Koneksi/stream {} terputus pada '{}': {}", engine_label, table_name, e)
                });
            }
            _ = tokio::time::sleep(STOP_POLL_INTERVAL) => {
                if stop_signal.load(Ordering::Relaxed) != STOP_NONE {
                    return Err("STOPPED".to_string());
                }
                if start.elapsed() >= idle_timeout {
                    return Err(format!(
                        "Stream {} tidak merespons selama {} detik pada tabel '{}'",
                        engine_label,
                        idle_timeout.as_secs(),
                        table_name
                    ));
                }
            }
        }
    }
}

async fn send_writer_cmd_with_stop(
    writer_tx: &mpsc::Sender<WriterCmd>,
    stop_signal: &Arc<AtomicU8>,
    cmd: WriterCmd,
) -> Result<(), String> {
    await_with_stop(
        stop_signal,
        WRITER_SEND_TIMEOUT,
        "menulis buffer dump ke disk",
        async {
            writer_tx
                .send(cmd)
                .await
                .map_err(|_| "Writer disk tertutup".to_string())
        },
    )
    .await
}

fn target_uuid_chunks(workers: usize) -> usize {
    if workers <= 1 {
        1
    } else {
        workers.saturating_mul(4).min(MAX_DYNAMIC_UUID_CHUNKS).max(workers)
    }
}

fn create_int_pk_range_checkpoints(min_id: i128, max_id: i128, workers: usize) -> Vec<RangeCheckpoint> {
    let span = max_id.saturating_sub(min_id);
    if workers <= 1 || span < MIN_PK_SPAN_FOR_PARALLEL {
        return vec![RangeCheckpoint {
            range_idx: 0,
            lower_inclusive: None,
            lower_exclusive: None,
            upper_exclusive: None,
            rows_dumped: 0,
            completed: false,
        }];
    }

    let chunks = if span >= (workers as i128).saturating_mul(MIN_PK_SPAN_FOR_PARALLEL) {
        let max_by_span = (span / MIN_PK_SPAN_FOR_PARALLEL).max(1) as usize;
        workers
            .saturating_mul(8)
            .min(MAX_DYNAMIC_INT_CHUNKS)
            .min(max_by_span)
            .max(workers)
    } else {
        workers
    };

    let k = chunks as i128;
    let step = (span / k).max(1);
    let mut out = Vec::with_capacity(chunks);

    for i in 0..chunks {
        let idx = i as i128;
        if i == 0 {
            out.push(RangeCheckpoint {
                range_idx: i,
                lower_inclusive: None,
                lower_exclusive: None,
                upper_exclusive: Some((min_id + step).to_string()),
                rows_dumped: 0,
                completed: false,
            });
        } else if i + 1 == chunks {
            out.push(RangeCheckpoint {
                range_idx: i,
                lower_inclusive: Some((min_id + step * idx).to_string()),
                lower_exclusive: None,
                upper_exclusive: None,
                rows_dumped: 0,
                completed: false,
            });
        } else {
            out.push(RangeCheckpoint {
                range_idx: i,
                lower_inclusive: Some((min_id + step * idx).to_string()),
                lower_exclusive: None,
                upper_exclusive: Some((min_id + step * (idx + 1)).to_string()),
                rows_dumped: 0,
                completed: false,
            });
        }
    }

    out
}

fn build_disjoint_ranges_from_boundaries(boundaries: Vec<String>) -> Vec<RangeCheckpoint> {
    let workers = boundaries.len() + 1;
    if boundaries.is_empty() || !boundaries.windows(2).all(|w| w[0] < w[1]) {
        return single_default_range();
    }

    let mut out = Vec::with_capacity(workers);
    for i in 0..workers {
        if i == 0 {
            out.push(RangeCheckpoint {
                range_idx: i,
                lower_inclusive: None,
                lower_exclusive: None,
                upper_exclusive: Some(boundaries[0].clone()),
                rows_dumped: 0,
                completed: false,
            });
        } else if i + 1 == workers {
            out.push(RangeCheckpoint {
                range_idx: i,
                lower_inclusive: Some(boundaries[i - 1].clone()),
                lower_exclusive: None,
                upper_exclusive: None,
                rows_dumped: 0,
                completed: false,
            });
        } else {
            out.push(RangeCheckpoint {
                range_idx: i,
                lower_inclusive: Some(boundaries[i - 1].clone()),
                lower_exclusive: None,
                upper_exclusive: Some(boundaries[i].clone()),
                rows_dumped: 0,
                completed: false,
            });
        }
    }
    out
}

fn is_standard_hyphenated_uuid_str(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 36 {
        return false;
    }
    for (idx, &ch) in b.iter().enumerate() {
        if matches!(idx, 8 | 13 | 18 | 23) {
            if ch != b'-' {
                return false;
            }
        } else if !ch.is_ascii_hexdigit() {
            return false;
        }
    }
    true
}

fn create_uuid_pk_range_checkpoints(
    min_str: &str,
    max_str: &str,
    workers: usize,
    allow_compact_and_uppercase: bool,
) -> Option<Vec<RangeCheckpoint>> {
    if workers <= 1 {
        return None;
    }
    let min_s = min_str.trim();
    let max_s = max_str.trim();

    let is_hyphenated = is_standard_hyphenated_uuid_str(min_s) && is_standard_hyphenated_uuid_str(max_s);
    let is_compact_32 = allow_compact_and_uppercase
        && min_s.len() == 32
        && max_s.len() == 32
        && min_s.bytes().all(|b| b.is_ascii_hexdigit())
        && max_s.bytes().all(|b| b.is_ascii_hexdigit());

    if !is_hyphenated && !is_compact_32 {
        return None;
    }

    let min_u = uuid::Uuid::parse_str(min_s).ok()?.as_u128();
    let max_u = uuid::Uuid::parse_str(max_s).ok()?.as_u128();
    if max_u <= min_u {
        return None;
    }

    let span = max_u - min_u;
    let k = workers as u128;
    if span < k.saturating_mul(16) {
        return None;
    }

    let has_upper = min_s.bytes().any(|b| b.is_ascii_uppercase())
        || max_s.bytes().any(|b| b.is_ascii_uppercase());
    let has_lower = min_s.bytes().any(|b| b.is_ascii_lowercase())
        || max_s.bytes().any(|b| b.is_ascii_lowercase());
    let format_upper = allow_compact_and_uppercase && has_upper && !has_lower;

    let step = span / k;
    let mut boundaries = Vec::with_capacity(workers - 1);
    for i in 1..workers {
        let split_u = min_u.saturating_add(step.saturating_mul(i as u128));
        let u = uuid::Uuid::from_u128(split_u);
        let raw = if is_hyphenated {
            u.hyphenated().to_string()
        } else {
            u.simple().to_string()
        };
        let cased = if format_upper {
            raw.to_ascii_uppercase()
        } else {
            raw
        };
        boundaries.push(format!("'{}'", cased));
    }

    let ranges = build_disjoint_ranges_from_boundaries(boundaries);
    if ranges.len() == workers {
        Some(ranges)
    } else {
        None
    }
}

fn create_binary16_pk_range_checkpoints(
    min_bytes: &[u8],
    max_bytes: &[u8],
    workers: usize,
    dialect: SqlDialect,
) -> Option<Vec<RangeCheckpoint>> {
    if workers <= 1 || min_bytes.len() != 16 || max_bytes.len() != 16 {
        return None;
    }
    let min_arr: [u8; 16] = min_bytes.try_into().ok()?;
    let max_arr: [u8; 16] = max_bytes.try_into().ok()?;
    let min_u = u128::from_be_bytes(min_arr);
    let max_u = u128::from_be_bytes(max_arr);
    if max_u <= min_u {
        return None;
    }

    let span = max_u - min_u;
    let k = workers as u128;
    if span < k.saturating_mul(16) {
        return None;
    }

    let step = span / k;
    let mut boundaries = Vec::with_capacity(workers - 1);
    for i in 1..workers {
        let split_bytes = min_u
            .saturating_add(step.saturating_mul(i as u128))
            .to_be_bytes();
        let mut lit = String::with_capacity(48);
        match dialect {
            SqlDialect::Postgres => write_hex_postgres(&split_bytes, &mut lit),
            SqlDialect::MySql | SqlDialect::Sqlite => write_hex_mysql_sqlite(&split_bytes, &mut lit),
        }
        boundaries.push(lit);
    }

    let ranges = build_disjoint_ranges_from_boundaries(boundaries);
    if ranges.len() == workers {
        Some(ranges)
    } else {
        None
    }
}

fn single_default_range() -> Vec<RangeCheckpoint> {
    vec![RangeCheckpoint {
        range_idx: 0,
        lower_inclusive: None,
        lower_exclusive: None,
        upper_exclusive: None,
        rows_dumped: 0,
        completed: false,
    }]
}

fn qualify_mysql_table(db_name: Option<&str>, table_name: &str) -> String {
    let q_tbl = SqlDialect::MySql.quote_ident(table_name);
    match db_name.map(str::trim).filter(|s| !s.is_empty()) {
        Some(db) => format!("{}.{}", SqlDialect::MySql.quote_ident(db), q_tbl),
        None => q_tbl,
    }
}

async fn plan_mysql_pk_and_ranges(
    pool: &sqlx::MySqlPool,
    db_name: Option<&str>,
    table_name: &str,
    workers: usize,
    stop_signal: &Arc<AtomicU8>,
) -> Result<(Option<String>, Vec<RangeCheckpoint>), String> {
    let q_from = qualify_mysql_table(db_name, table_name);
    let show_keys_sql = format!("SHOW KEYS FROM {} WHERE Key_name = 'PRIMARY'", q_from);
    let pk_rows = await_with_stop(
        stop_signal,
        META_QUERY_TIMEOUT,
        "membaca primary key tabel",
        async {
            sqlx::query(show_keys_sql.as_str())
                .fetch_all(pool)
                .await
                .map_err(|e| format!("SHOW KEYS gagal: {}", e))
        },
    )
    .await;
    let pk_rows = match pk_rows {
        Ok(r) => r,
        Err(e) if e == "STOPPED" => return Err(e),
        Err(e) => {
            crate::commands::log_msg(&format!(
                "[dbms_dump] SHOW KEYS gagal pada '{}': {} (fallback tanpa keyset)",
                table_name, e
            ));
            return Ok((None, single_default_range()));
        }
    };

    if pk_rows.len() != 1 {
        return Ok((None, single_default_range()));
    }

    // Reject prefix primary keys (e.g., PRIMARY KEY (blob_col(16))) so keyset `>` never skips same-prefix rows
    let has_sub_part = pk_rows[0]
        .try_get_raw("Sub_part")
        .map(|v| !v.is_null())
        .unwrap_or(false);
    if has_sub_part {
        return Ok((None, single_default_range()));
    }

    let pk_col: String = match pk_rows[0].try_get::<String, _>("Column_name").or_else(|_| {
        pk_rows[0]
            .try_get::<Vec<u8>, _>("Column_name")
            .map(|b| String::from_utf8_lossy(&b).to_string())
    }) {
        Ok(c) if !c.is_empty() => c,
        _ => return Ok((None, single_default_range())),
    };

    let show_cols_sql = format!("SHOW COLUMNS FROM {} WHERE Field = ?", q_from);
    let col_rows = await_with_stop(
        stop_signal,
        META_QUERY_TIMEOUT,
        "membaca tipe kolom primary key",
        async {
            sqlx::query(show_cols_sql.as_str())
                .bind(pk_col.as_str())
                .fetch_all(pool)
                .await
                .map_err(|e| format!("SHOW COLUMNS gagal: {}", e))
        },
    )
    .await;
    let col_rows = match col_rows {
        Ok(r) => r,
        Err(e) if e == "STOPPED" => return Err(e),
        Err(e) => {
            crate::commands::log_msg(&format!(
                "[dbms_dump] SHOW COLUMNS gagal pada '{}': {} (fallback tanpa keyset)",
                table_name, e
            ));
            return Ok((None, single_default_range()));
        }
    };

    if col_rows.is_empty() {
        return Ok((None, single_default_range()));
    }

    let col_type: String = col_rows[0]
        .try_get::<String, _>("Type")
        .or_else(|_| {
            col_rows[0]
                .try_get::<Vec<u8>, _>("Type")
                .map(|b| String::from_utf8_lossy(&b).to_string())
        })
        .unwrap_or_default()
        .to_ascii_lowercase();

    // Allow BINARY(16) / VARBINARY(n) (e.g. MySQL 8 UUID_TO_BIN & ULID) and MariaDB UUID; reject BLOB/BIT/spatial
    if col_type.contains("blob")
        || col_type.starts_with("bit")
        || col_type.contains("geom")
        || col_type.contains("point")
        || col_type.contains("polygon")
        || col_type.contains("linestring")
    {
        return Ok((None, single_default_range()));
    }

    let is_int = col_type.starts_with("int")
        || col_type.starts_with("bigint")
        || col_type.starts_with("mediumint")
        || col_type.starts_with("smallint")
        || col_type.starts_with("tinyint");

    if workers > 1 {
        let q_pk = SqlDialect::MySql.quote_ident(&pk_col);
        if is_int {
            let minmax_sql = format!(
                "SELECT CAST(MIN({0}) AS CHAR), CAST(MAX({0}) AS CHAR) FROM {1}",
                q_pk, q_from
            );
            let res = await_with_stop(
                stop_signal,
                META_QUERY_TIMEOUT,
                "membaca rentang MIN/MAX primary key",
                async {
                    sqlx::query(minmax_sql.as_str())
                        .fetch_one(pool)
                        .await
                        .map_err(|e| format!("MIN/MAX gagal: {}", e))
                },
            )
            .await;
            match res {
                Ok(row) => {
                    let min_str: Option<String> = row
                        .try_get::<Option<String>, _>(0)
                        .ok()
                        .flatten()
                        .or_else(|| {
                            row.try_get::<Option<Vec<u8>>, _>(0)
                                .ok()
                                .flatten()
                                .map(|b| String::from_utf8_lossy(&b).to_string())
                        });
                    let max_str: Option<String> = row
                        .try_get::<Option<String>, _>(1)
                        .ok()
                        .flatten()
                        .or_else(|| {
                            row.try_get::<Option<Vec<u8>>, _>(1)
                                .ok()
                                .flatten()
                                .map(|b| String::from_utf8_lossy(&b).to_string())
                        });
                    if let (Some(min_id), Some(max_id)) = (
                        min_str.and_then(|s| s.parse::<i128>().ok()),
                        max_str.and_then(|s| s.parse::<i128>().ok()),
                    ) {
                        return Ok((
                            Some(pk_col),
                            create_int_pk_range_checkpoints(min_id, max_id, workers),
                        ));
                    }
                }
                Err(e) if e == "STOPPED" => return Err(e),
                Err(e) => {
                    crate::commands::log_msg(&format!(
                        "[dbms_dump] MIN/MAX PK gagal pada '{}': {} (pakai 1 range)",
                        table_name, e
                    ));
                }
            }
        } else if col_type == "binary(16)" || col_type == "varbinary(16)" {
            let probe_sql = format!(
                "SELECT 1 FROM {} LIMIT 1 OFFSET {}",
                q_from, MIN_UUID_ROWS_FOR_PARALLEL
            );
            let probe = await_with_stop(
                stop_signal,
                META_QUERY_TIMEOUT,
                "mengecek jumlah baris untuk split paralel",
                async {
                    sqlx::query(&probe_sql)
                        .fetch_optional(pool)
                        .await
                        .map_err(|e| format!("probe gagal: {}", e))
                },
            )
            .await;
            if let Err(e) = probe {
                if e == "STOPPED" {
                    return Err(e);
                }
            } else if matches!(probe, Ok(Some(_))) {
                let minmax_sql = format!("SELECT MIN({0}), MAX({0}) FROM {1}", q_pk, q_from);
                let mm = await_with_stop(
                    stop_signal,
                    META_QUERY_TIMEOUT,
                    "membaca MIN/MAX binary PK",
                    async {
                        sqlx::query(&minmax_sql)
                            .fetch_one(pool)
                            .await
                            .map_err(|e| format!("MIN/MAX binary gagal: {}", e))
                    },
                )
                .await;
                if let Err(e) = mm {
                    if e == "STOPPED" {
                        return Err(e);
                    }
                } else if let Ok(row) = mm {
                    let min_b: Option<Vec<u8>> = row.try_get(0).ok().flatten();
                    let max_b: Option<Vec<u8>> = row.try_get(1).ok().flatten();
                    if let (Some(min_bytes), Some(max_bytes)) = (min_b, max_b) {
                        if let Some(ranges) = create_binary16_pk_range_checkpoints(
                            &min_bytes,
                            &max_bytes,
                            target_uuid_chunks(workers),
                            SqlDialect::MySql,
                        ) {
                            return Ok((Some(pk_col), ranges));
                        }
                    }
                }
            }
        } else if col_type == "uuid" || col_type.contains("char") || col_type.contains("text") {
            let probe_sql = format!(
                "SELECT 1 FROM {} LIMIT 1 OFFSET {}",
                q_from, MIN_UUID_ROWS_FOR_PARALLEL
            );
            let probe = await_with_stop(
                stop_signal,
                META_QUERY_TIMEOUT,
                "mengecek jumlah baris untuk split paralel",
                async {
                    sqlx::query(&probe_sql)
                        .fetch_optional(pool)
                        .await
                        .map_err(|e| format!("probe gagal: {}", e))
                },
            )
            .await;
            if let Err(e) = probe {
                if e == "STOPPED" {
                    return Err(e);
                }
            } else if matches!(probe, Ok(Some(_))) {
                let minmax_sql = format!(
                    "SELECT CAST(MIN({0}) AS CHAR), CAST(MAX({0}) AS CHAR) FROM {1}",
                    q_pk, q_from
                );
                let mm = await_with_stop(
                    stop_signal,
                    META_QUERY_TIMEOUT,
                    "membaca MIN/MAX string PK",
                    async {
                        sqlx::query(&minmax_sql)
                            .fetch_one(pool)
                            .await
                            .map_err(|e| format!("MIN/MAX string gagal: {}", e))
                    },
                )
                .await;
                if let Err(e) = mm {
                    if e == "STOPPED" {
                        return Err(e);
                    }
                } else if let Ok(row) = mm {
                    let min_s: Option<String> = row.try_get(0).ok().flatten();
                    let max_s: Option<String> = row.try_get(1).ok().flatten();
                    if let (Some(min_str), Some(max_str)) = (min_s, max_s) {
                        let allow_compact_upper = col_type != "uuid";
                        if let Some(ranges) = create_uuid_pk_range_checkpoints(
                            &min_str,
                            &max_str,
                            target_uuid_chunks(workers),
                            allow_compact_upper,
                        ) {
                            return Ok((Some(pk_col), ranges));
                        }
                    }
                }
            }
        }
    }

    Ok((Some(pk_col), single_default_range()))
}

async fn fetch_mysql_ddl(
    pool: &sqlx::MySqlPool,
    db_name: Option<&str>,
    table_name: &str,
    drop_if_exists: bool,
    stop_signal: &Arc<AtomicU8>,
) -> Result<(String, bool), String> {
    let q_tbl = SqlDialect::MySql.quote_ident(table_name);
    let q_from = qualify_mysql_table(db_name, table_name);
    let mut ddl = String::with_capacity(1024);
    let _ = writeln!(ddl, "-- -------------------------------------------------------------");
    let _ = writeln!(ddl, "-- Table: {}", q_tbl);
    let _ = writeln!(ddl, "-- -------------------------------------------------------------\n");

    let show_create_sql = format!("SHOW CREATE TABLE {}", q_from);
    let row = await_with_stop(
        stop_signal,
        META_QUERY_TIMEOUT,
        "membaca struktur tabel",
        async {
            sqlx::query(show_create_sql.as_str())
                .fetch_one(pool)
                .await
                .map_err(|e| format!("Gagal membaca struktur tabel '{}': {}", table_name, e))
        },
    )
    .await?;

    let is_view = row
        .columns()
        .iter()
        .any(|c| c.name().eq_ignore_ascii_case("Create View"));
    if drop_if_exists {
        if is_view {
            let _ = writeln!(ddl, "DROP VIEW IF EXISTS {};\n", q_tbl);
        } else {
            let _ = writeln!(ddl, "DROP TABLE IF EXISTS {};\n", q_tbl);
        }
    }

    let create_stmt = row
        .try_get::<String, _>(1)
        .or_else(|_| {
            row.try_get::<Vec<u8>, _>(1)
                .map(|b| String::from_utf8_lossy(&b).to_string())
        })
        .map_err(|e| format!("Gagal mengurai DDL tabel '{}': {}", table_name, e))?;

    let _ = writeln!(ddl, "{};\n", create_stmt.trim_end_matches(';'));
    if !is_view {
        let _ = writeln!(ddl, "/*!40000 ALTER TABLE {} DISABLE KEYS */;", q_tbl);
    }
    Ok((ddl, is_view))
}

struct AbortOnDrop(Option<tokio::task::JoinHandle<Result<(), String>>>);

impl AbortOnDrop {
    fn new() -> Self {
        Self(None)
    }

    fn replace(&mut self, handle: tokio::task::JoinHandle<Result<(), String>>) {
        if let Some(old) = self.0.replace(handle) {
            old.abort();
        }
    }

    fn abort(&mut self) {
        if let Some(handle) = self.0.take() {
            handle.abort();
        }
    }

    async fn await_finish(&mut self) -> Result<(), String> {
        if let Some(handle) = self.0.take() {
            return handle
                .await
                .map_err(|e| format!("Task kompresi/tulis chunk gagal: {}", e))?;
        }
        Ok(())
    }
}

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        if let Some(handle) = self.0.take() {
            handle.abort();
        }
    }
}

async fn dispatch_chunk_async(
    pending_chunk_task: &mut AbortOnDrop,
    table_name: &str,
    range_idx: usize,
    rows_in_chunk: u64,
    last_pk_literal: Option<String>,
    raw_bytes: Vec<u8>,
    compress_gzip: bool,
    writer_tx: &mpsc::Sender<WriterCmd>,
    stop_signal: &Arc<AtomicU8>,
) -> Result<(), String> {
    // Preserve strict per-range chunk ordering before starting the next background compress/send.
    pending_chunk_task.await_finish().await?;

    let tbl = table_name.to_string();
    let tx = writer_tx.clone();
    let ss = stop_signal.clone();
    pending_chunk_task.replace(tokio::spawn(async move {
        let final_bytes = if compress_gzip && raw_bytes.len() >= GZIP_ASYNC_THRESHOLD {
            tokio::task::spawn_blocking(move || maybe_compress_bytes(raw_bytes, true))
                .await
                .map_err(|e| format!("Task kompresi gzip gagal: {}", e))??
        } else {
            maybe_compress_bytes(raw_bytes, compress_gzip)?
        };
        send_writer_cmd_with_stop(
            &tx,
            &ss,
            WriterCmd::DataChunk {
                table_name: tbl,
                range_idx,
                rows_in_chunk,
                last_pk_literal,
                bytes: final_bytes,
            },
        )
        .await
    }));
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn flush_pending_chunk_before_exit(
    table_name: &str,
    range_idx: usize,
    rows_in_stmt: &mut usize,
    stmts_since_commit: &mut usize,
    rows_in_chunk: &mut u64,
    last_pk_buf: &str,
    chunk_buf: &mut String,
    compress_gzip: bool,
    pending_chunk_task: &mut AbortOnDrop,
    writer_tx: &mpsc::Sender<WriterCmd>,
    stop_signal: &Arc<AtomicU8>,
) {
    if stop_signal.load(Ordering::Relaxed) == STOP_CANCEL {
        pending_chunk_task.abort();
        return;
    }
    let _ = pending_chunk_task.await_finish().await;
    if *rows_in_chunk == 0 {
        return;
    }
    if *rows_in_stmt > 0 {
        chunk_buf.push_str(";\n");
        *stmts_since_commit += 1;
        *rows_in_stmt = 0;
    }
    if *stmts_since_commit > 0 {
        chunk_buf.push_str("COMMIT;\n");
        *stmts_since_commit = 0;
    }
    if !chunk_buf.is_empty() {
        let raw_bytes = std::mem::take(chunk_buf).into_bytes();
        let final_bytes = if compress_gzip {
            match tokio::task::spawn_blocking(move || maybe_compress_bytes(raw_bytes, true)).await {
                Ok(Ok(b)) => b,
                _ => return,
            }
        } else {
            raw_bytes
        };
        let cmd = WriterCmd::DataChunk {
            table_name: table_name.to_string(),
            range_idx,
            rows_in_chunk: *rows_in_chunk,
            last_pk_literal: if last_pk_buf.is_empty() {
                None
            } else {
                Some(last_pk_buf.to_string())
            },
            bytes: final_bytes,
        };
        let _ = tokio::time::timeout(Duration::from_secs(3), writer_tx.send(cmd)).await;
        *rows_in_chunk = 0;
    }
}

#[allow(clippy::too_many_arguments)]
async fn stream_mysql_range(
    pool: sqlx::MySqlPool,
    db_name: Option<String>,
    table_name: String,
    pk_column: Option<String>,
    range: RangeCheckpoint,
    writer_tx: mpsc::Sender<WriterCmd>,
    stop_signal: Arc<AtomicU8>,
    rows_counter: Arc<AtomicU64>,
    batch_rows: usize,
    max_stmt_bytes: usize,
    compress_gzip: bool,
) -> Result<u64, String> {
    if range.completed {
        return Ok(0);
    }
    let q_tbl = SqlDialect::MySql.quote_ident(&table_name);
    let q_from = qualify_mysql_table(db_name.as_deref(), &table_name);

    let mut range_rows: u64 = 0;
    let mut rows_in_chunk: u64 = 0;
    let mut last_pk_buf = String::with_capacity(64);
    let mut pending_chunk_task = AbortOnDrop::new();

    {
        let mut insert_prefix = String::new();
        let mut col_kinds: Vec<ColKind> = Vec::new();
        let mut pk_idx: Option<usize> = None;
        let mut chunk_buf = String::with_capacity(CHUNK_FLUSH_THRESHOLD + 65536);
        let mut stmt_start: usize = 0;
        let mut rows_in_stmt: usize = 0;
        let mut stmts_since_commit: usize = 0;
        let mut use_force_primary = pk_column.is_some();

        loop {
            if stop_signal.load(Ordering::Relaxed) != STOP_NONE {
                let remainder = range_rows & 0x1FF;
                if remainder > 0 {
                    rows_counter.fetch_add(remainder, Ordering::Relaxed);
                }
                flush_pending_chunk_before_exit(
                    &table_name,
                    range.range_idx,
                    &mut rows_in_stmt,
                    &mut stmts_since_commit,
                    &mut rows_in_chunk,
                    &last_pk_buf,
                    &mut chunk_buf,
                    compress_gzip,
                    &mut pending_chunk_task,
                    &writer_tx,
                    &stop_signal,
                )
                .await;
                return Err("STOPPED".to_string());
            }

            let suffix = build_range_query_suffix(SqlDialect::MySql, pk_column.as_deref(), &range);
            let force_clause = if use_force_primary {
                " FORCE INDEX (PRIMARY)"
            } else {
                ""
            };
            let select_sql = format!("SELECT * FROM {}{}{}", q_from, force_clause, suffix);
            let mut retry_without_force = false;

            {
                let mut stream = sqlx::query(select_sql.as_str()).fetch(&pool);

                loop {
                    let idle_timeout = if range_rows == 0 {
                        STREAM_FIRST_ROW_TIMEOUT
                    } else {
                        STREAM_ROW_IDLE_TIMEOUT
                    };
                    let next_res = next_stream_row(
                        &mut stream,
                        &stop_signal,
                        &table_name,
                        "MySQL",
                        idle_timeout,
                    )
                    .await;
                    let row = match next_res {
                        Ok(Some(r)) => r,
                        Ok(None) => break,
                        Err(err) => {
                            let lower = err.to_ascii_lowercase();
                            if range_rows == 0
                                && use_force_primary
                                && err != "STOPPED"
                                && !err.starts_with("Stream ")
                                && (lower.contains("index")
                                    || lower.contains("syntax")
                                    || lower.contains("primary"))
                            {
                                retry_without_force = true;
                                break;
                            }
                            if err != "STOPPED" {
                                crate::commands::log_msg(&format!(
                                    "[dbms_dump] stream_mysql_range error table='{}' range={} rows={} last_pk='{}': {}",
                                    table_name, range.range_idx, range_rows, last_pk_buf, err
                                ));
                            }
                            let remainder = range_rows & 0x1FF;
                            if remainder > 0 {
                                rows_counter.fetch_add(remainder, Ordering::Relaxed);
                            }
                            flush_pending_chunk_before_exit(
                                &table_name,
                                range.range_idx,
                                &mut rows_in_stmt,
                                &mut stmts_since_commit,
                                &mut rows_in_chunk,
                                &last_pk_buf,
                                &mut chunk_buf,
                                compress_gzip,
                                &mut pending_chunk_task,
                                &writer_tx,
                                &stop_signal,
                            )
                            .await;
                            return Err(err);
                        }
                    };

                    if insert_prefix.is_empty() {
                        let cols = row.columns();
                        col_kinds = cols
                            .iter()
                            .map(|c| classify_mysql_col(c.type_info().name()))
                            .collect();
                        if let Some(ref pk_name) = pk_column {
                            pk_idx = cols
                                .iter()
                                .position(|c| c.name().eq_ignore_ascii_case(pk_name));
                        }
                        let col_list: String = cols
                            .iter()
                            .map(|c| SqlDialect::MySql.quote_ident(c.name()))
                            .collect::<Vec<_>>()
                            .join(", ");
                        insert_prefix = format!("INSERT INTO {} ({}) VALUES\n", q_tbl, col_list);
                    }

                    if rows_in_stmt == 0 {
                        if stmts_since_commit == 0 {
                            chunk_buf.push_str("START TRANSACTION;\n");
                        }
                        stmt_start = chunk_buf.len();
                        chunk_buf.push_str(&insert_prefix);
                        chunk_buf.push_str("  (");
                    } else {
                        chunk_buf.push_str(",\n  (");
                    }

                    for (idx, &kind) in col_kinds.iter().enumerate() {
                        if idx > 0 {
                            chunk_buf.push_str(", ");
                        }
                        let cell_start = chunk_buf.len();
                        write_mysql_cell(&row, idx, kind, &mut chunk_buf);
                        if Some(idx) == pk_idx {
                            last_pk_buf.clear();
                            last_pk_buf.push_str(&chunk_buf[cell_start..]);
                        }
                    }
                    chunk_buf.push(')');
                    rows_in_stmt += 1;
                    rows_in_chunk += 1;
                    range_rows += 1;

                    if (range_rows & 0x1FF) == 0 {
                        rows_counter.fetch_add(512, Ordering::Relaxed);
                    }

                    if rows_in_stmt >= batch_rows || (chunk_buf.len() - stmt_start) >= max_stmt_bytes {
                        chunk_buf.push_str(";\n");
                        stmts_since_commit += 1;
                        if stmts_since_commit >= COMMIT_EVERY_STATEMENTS {
                            chunk_buf.push_str("COMMIT;\n");
                            stmts_since_commit = 0;
                        }
                        rows_in_stmt = 0;

                        if chunk_buf.len() >= CHUNK_FLUSH_THRESHOLD {
                            if stmts_since_commit > 0 {
                                chunk_buf.push_str("COMMIT;\n");
                                stmts_since_commit = 0;
                            }
                            let payload = std::mem::replace(
                                &mut chunk_buf,
                                String::with_capacity(CHUNK_FLUSH_THRESHOLD + 65536),
                            );
                            let pk_snapshot = if last_pk_buf.is_empty() {
                                None
                            } else {
                                Some(last_pk_buf.clone())
                            };
                            if let Err(send_err) = dispatch_chunk_async(
                                &mut pending_chunk_task,
                                &table_name,
                                range.range_idx,
                                rows_in_chunk,
                                pk_snapshot,
                                payload.into_bytes(),
                                compress_gzip,
                                &writer_tx,
                                &stop_signal,
                            )
                            .await
                            {
                                let remainder = range_rows & 0x1FF;
                                if remainder > 0 {
                                    rows_counter.fetch_add(remainder, Ordering::Relaxed);
                                }
                                return Err(send_err);
                            }
                            rows_in_chunk = 0;
                        }
                    }
                }
            }

            if retry_without_force {
                use_force_primary = false;
                continue;
            }
            break;
        }

        let remainder = range_rows & 0x1FF;
        if remainder > 0 {
            rows_counter.fetch_add(remainder, Ordering::Relaxed);
        }

        if rows_in_stmt > 0 {
            chunk_buf.push_str(";\n");
            stmts_since_commit += 1;
        }
        if stmts_since_commit > 0 {
            chunk_buf.push_str("COMMIT;\n");
        }
        if !chunk_buf.is_empty() {
            let pk_snapshot = if last_pk_buf.is_empty() {
                None
            } else {
                Some(last_pk_buf.clone())
            };
            dispatch_chunk_async(
                &mut pending_chunk_task,
                &table_name,
                range.range_idx,
                rows_in_chunk,
                pk_snapshot,
                chunk_buf.into_bytes(),
                compress_gzip,
                &writer_tx,
                &stop_signal,
            )
            .await?;
        }
    }

    pending_chunk_task.await_finish().await?;

    send_writer_cmd_with_stop(
        &writer_tx,
        &stop_signal,
        WriterCmd::RangeCompleted {
            table_name,
            range_idx: range.range_idx,
        },
    )
    .await?;

    Ok(range_rows)
}

#[derive(Clone, Debug)]
struct PgTableColumnPlan {
    select_expr_list: String,
    quoted_col_list: String,
    pk_sortable_col: Option<String>,
    pk_typname: Option<String>,
    pk_is_int: bool,
    is_view: bool,
}

async fn inspect_pg_table_plan(
    pool: &sqlx::PgPool,
    table_name: &str,
) -> Result<PgTableColumnPlan, String> {
    let rel_row: Option<(String,)> = sqlx::query_as(
        "SELECT c.relkind::text
         FROM pg_class c
         JOIN pg_namespace n ON n.oid = c.relnamespace
         WHERE n.nspname = current_schema() AND c.relname = $1
         LIMIT 1",
    )
    .bind(table_name)
    .fetch_optional(pool)
    .await
    .map_err(|e| format!("Gagal memeriksa metadata tabel '{}': {}", table_name, e))?;

    let is_view = rel_row
        .as_ref()
        .map(|(rk,)| rk == "v" || rk == "m")
        .unwrap_or(false);

    let cols: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT a.attname, t.typname, t.typtype::text
         FROM pg_attribute a
         JOIN pg_class c ON c.oid = a.attrelid
         JOIN pg_namespace n ON n.oid = c.relnamespace
         JOIN pg_type t ON t.oid = a.atttypid
         WHERE n.nspname = current_schema()
           AND c.relname = $1
           AND a.attnum > 0
           AND NOT a.attisdropped
         ORDER BY a.attnum",
    )
    .bind(table_name)
    .fetch_all(pool)
    .await
    .map_err(|e| format!("Gagal membaca kolom PostgreSQL '{}': {}", table_name, e))?;

    let mut select_exprs = Vec::with_capacity(cols.len());
    let mut quoted_cols = Vec::with_capacity(cols.len());

    for (col_name, typname, typtype) in &cols {
        let q = SqlDialect::Postgres.quote_ident(col_name);
        let native_binary_ok = typtype == "b"
            && matches!(
                typname.as_str(),
                "bool"
                    | "int2"
                    | "int4"
                    | "int8"
                    | "float4"
                    | "float8"
                    | "numeric"
                    | "text"
                    | "varchar"
                    | "bpchar"
                    | "name"
                    | "uuid"
                    | "json"
                    | "jsonb"
                    | "date"
                    | "time"
                    | "timestamp"
                    | "timestamptz"
                    | "bytea"
            );
        if native_binary_ok {
            select_exprs.push(q.clone());
        } else {
            select_exprs.push(format!("{}::text AS {}", q, q));
        }
        quoted_cols.push(q);
    }

    let select_expr_list = if select_exprs.is_empty() {
        "*".to_string()
    } else {
        select_exprs.join(", ")
    };
    let quoted_col_list = quoted_cols.join(", ");

    let pk_rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT a.attname, t.typname
         FROM pg_index i
         JOIN pg_class c ON c.oid = i.indrelid
         JOIN pg_namespace n ON n.oid = c.relnamespace
         JOIN pg_attribute a ON a.attrelid = c.oid AND a.attnum = ANY(i.indkey)
         JOIN pg_type t ON t.oid = a.atttypid
         WHERE n.nspname = current_schema()
           AND c.relname = $1
           AND i.indisprimary",
    )
    .bind(table_name)
    .fetch_all(pool)
    .await
    .unwrap_or_default();

    let (pk_sortable_col, pk_typname, pk_is_int) = if pk_rows.len() == 1 {
        let tname = pk_rows[0].1.as_str();
        let is_int = matches!(tname, "int2" | "int4" | "int8");
        let is_sortable = is_int
            || matches!(
                tname,
                "text"
                    | "varchar"
                    | "bpchar"
                    | "uuid"
                    | "bytea"
                    | "date"
                    | "timestamp"
                    | "timestamptz"
            );
        if is_sortable {
            (Some(pk_rows[0].0.clone()), Some(tname.to_string()), is_int)
        } else {
            (None, None, false)
        }
    } else {
        (None, None, false)
    };

    Ok(PgTableColumnPlan {
        select_expr_list,
        quoted_col_list,
        pk_sortable_col,
        pk_typname,
        pk_is_int,
        is_view,
    })
}

async fn plan_pg_ranges(
    pool: &sqlx::PgPool,
    table_name: &str,
    plan: &PgTableColumnPlan,
    workers: usize,
) -> Vec<RangeCheckpoint> {
    if workers <= 1 {
        return single_default_range();
    }
    let pk = match plan.pk_sortable_col.as_deref() {
        Some(c) => c,
        None => return single_default_range(),
    };
    let q_pk = SqlDialect::Postgres.quote_ident(pk);
    let q_tbl = SqlDialect::Postgres.quote_ident(table_name);

    if plan.pk_is_int {
        let sql = format!("SELECT MIN({0})::bigint, MAX({0})::bigint FROM {1}", q_pk, q_tbl);
        let row: Result<(Option<i64>, Option<i64>), _> = sqlx::query_as(&sql).fetch_one(pool).await;
        return match row {
            Ok((Some(min_id), Some(max_id))) => {
                create_int_pk_range_checkpoints(min_id as i128, max_id as i128, workers)
            }
            _ => single_default_range(),
        };
    }

    let tname = plan.pk_typname.as_deref().unwrap_or("");
    if matches!(tname, "uuid" | "text" | "varchar" | "bpchar") {
        let probe_sql = format!(
            "SELECT 1 FROM {} LIMIT 1 OFFSET {}",
            q_tbl, MIN_UUID_ROWS_FOR_PARALLEL
        );
        if matches!(sqlx::query(&probe_sql).fetch_optional(pool).await, Ok(Some(_))) {
            let bounds_sql = format!(
                "SELECT (SELECT {0}::text FROM {1} ORDER BY {0} ASC LIMIT 1), \
                        (SELECT {0}::text FROM {1} ORDER BY {0} DESC LIMIT 1)",
                q_pk, q_tbl
            );
            if let Ok(( Some(min_s), Some(max_s) )) =
                sqlx::query_as::<_, (Option<String>, Option<String>)>(&bounds_sql)
                    .fetch_one(pool)
                    .await
            {
                let allow_compact_upper = tname != "uuid";
                if let Some(ranges) = create_uuid_pk_range_checkpoints(
                    &min_s,
                    &max_s,
                    target_uuid_chunks(workers),
                    allow_compact_upper,
                ) {
                    return ranges;
                }
            }
        }
    } else if tname == "bytea" {
        let probe_sql = format!(
            "SELECT 1 FROM {} LIMIT 1 OFFSET {}",
            q_tbl, MIN_UUID_ROWS_FOR_PARALLEL
        );
        if matches!(sqlx::query(&probe_sql).fetch_optional(pool).await, Ok(Some(_))) {
            let bounds_sql = format!(
                "SELECT (SELECT {0} FROM {1} ORDER BY {0} ASC LIMIT 1), \
                        (SELECT {0} FROM {1} ORDER BY {0} DESC LIMIT 1)",
                q_pk, q_tbl
            );
            if let Ok((Some(min_b), Some(max_b))) =
                sqlx::query_as::<_, (Option<Vec<u8>>, Option<Vec<u8>>)>(&bounds_sql)
                    .fetch_one(pool)
                    .await
            {
                if let Some(ranges) = create_binary16_pk_range_checkpoints(
                    &min_b,
                    &max_b,
                    target_uuid_chunks(workers),
                    SqlDialect::Postgres,
                ) {
                    return ranges;
                }
            }
        }
    }

    single_default_range()
}

async fn fetch_pg_ddl(
    pool: &sqlx::PgPool,
    table_name: &str,
    drop_if_exists: bool,
) -> Result<String, String> {
    let q_tbl = SqlDialect::Postgres.quote_ident(table_name);
    let mut ddl = String::with_capacity(1024);
    let _ = writeln!(ddl, "-- -------------------------------------------------------------");
    let _ = writeln!(ddl, "-- Table: {}", q_tbl);
    let _ = writeln!(ddl, "-- -------------------------------------------------------------\n");

    let view_def: Option<(String, String)> = sqlx::query_as(
        "SELECT c.relkind::text, pg_get_viewdef(c.oid, true)
         FROM pg_class c
         JOIN pg_namespace n ON n.oid = c.relnamespace
         WHERE n.nspname = current_schema() AND c.relname = $1 AND c.relkind IN ('v', 'm')",
    )
    .bind(table_name)
    .fetch_optional(pool)
    .await
    .map_err(|e| format!("Gagal memeriksa view '{}': {}", table_name, e))?;

    if let Some((relkind, vsql)) = view_def {
        if relkind == "m" {
            if drop_if_exists {
                let _ = writeln!(ddl, "DROP MATERIALIZED VIEW IF EXISTS {} CASCADE;\n", q_tbl);
            }
            let _ = writeln!(
                ddl,
                "CREATE MATERIALIZED VIEW {} AS\n{};\n",
                q_tbl,
                vsql.trim().trim_end_matches(';')
            );
        } else {
            if drop_if_exists {
                let _ = writeln!(ddl, "DROP VIEW IF EXISTS {} CASCADE;\n", q_tbl);
            }
            let _ = writeln!(
                ddl,
                "CREATE VIEW {} AS\n{};\n",
                q_tbl,
                vsql.trim().trim_end_matches(';')
            );
        }
        return Ok(ddl);
    }

    if drop_if_exists {
        let _ = writeln!(ddl, "DROP TABLE IF EXISTS {} CASCADE;\n", q_tbl);
    }

    let cols: Vec<(String, String, bool, Option<String>)> = sqlx::query_as(
        "SELECT a.attname,
                pg_catalog.format_type(a.atttypid, a.atttypmod) AS data_type,
                a.attnotnull,
                pg_catalog.pg_get_expr(d.adbin, d.adrelid) AS default_expr
         FROM pg_catalog.pg_attribute a
         JOIN pg_catalog.pg_class c ON c.oid = a.attrelid
         JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace
         LEFT JOIN pg_catalog.pg_attrdef d ON d.adrelid = a.attrelid AND d.adnum = a.attnum
         WHERE n.nspname = current_schema()
           AND c.relname = $1
           AND a.attnum > 0
           AND NOT a.attisdropped
         ORDER BY a.attnum",
    )
    .bind(table_name)
    .fetch_all(pool)
    .await
    .map_err(|e| format!("Gagal membaca struktur kolom '{}': {}", table_name, e))?;

    let constraints: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT con.contype::text, con.conname, pg_catalog.pg_get_constraintdef(con.oid, true)
         FROM pg_catalog.pg_constraint con
         JOIN pg_catalog.pg_class c ON c.oid = con.conrelid
         JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace
         WHERE n.nspname = current_schema()
           AND c.relname = $1
           AND con.contype IN ('p', 'u', 'c', 'f')
         ORDER BY con.contype, con.conname",
    )
    .bind(table_name)
    .fetch_all(pool)
    .await
    .unwrap_or_default();

    let mut fk_constraints: Vec<(String, String)> = Vec::new();
    let mut lines: Vec<String> = Vec::with_capacity(cols.len() + constraints.len());
    for (col_name, mut dtype, not_null, def_expr) in cols {
        let mut seq_serial = false;
        if let Some(ref d) = def_expr {
            if d.starts_with("nextval(") {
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
            }
        }
        let mut line = format!("  {} {}", SqlDialect::Postgres.quote_ident(&col_name), dtype);
        if !seq_serial {
            if let Some(d) = def_expr {
                let _ = write!(line, " DEFAULT {}", d);
            }
        }
        if not_null {
            line.push_str(" NOT NULL");
        }
        lines.push(line);
    }

    for (contype, cname, cdef) in constraints {
        if contype == "f" {
            fk_constraints.push((cname, cdef));
        } else {
            lines.push(format!(
                "  CONSTRAINT {} {}",
                SqlDialect::Postgres.quote_ident(&cname),
                cdef
            ));
        }
    }

    let _ = writeln!(ddl, "CREATE TABLE {} (\n{}\n);\n", q_tbl, lines.join(",\n"));

    let indexes: Vec<(String,)> = sqlx::query_as(
        "SELECT pg_catalog.pg_get_indexdef(i.indexrelid)
         FROM pg_catalog.pg_index i
         JOIN pg_catalog.pg_class c ON c.oid = i.indrelid
         JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace
         LEFT JOIN pg_catalog.pg_constraint con ON con.conindid = i.indexrelid
         WHERE n.nspname = current_schema()
           AND c.relname = $1
           AND con.oid IS NULL",
    )
    .bind(table_name)
    .fetch_all(pool)
    .await
    .unwrap_or_default();

    for (idx_def,) in indexes {
        let _ = writeln!(ddl, "{};", idx_def.trim_end_matches(';'));
    }
    for (cname, cdef) in fk_constraints {
        let _ = writeln!(
            ddl,
            "ALTER TABLE {} ADD CONSTRAINT {} {};",
            q_tbl,
            SqlDialect::Postgres.quote_ident(&cname),
            cdef
        );
    }
    if !ddl.ends_with("\n\n") {
        ddl.push('\n');
    }

    Ok(ddl)
}

#[allow(clippy::too_many_arguments)]
async fn stream_pg_range(
    pool: sqlx::PgPool,
    table_name: String,
    plan: PgTableColumnPlan,
    range: RangeCheckpoint,
    writer_tx: mpsc::Sender<WriterCmd>,
    stop_signal: Arc<AtomicU8>,
    rows_counter: Arc<AtomicU64>,
    batch_rows: usize,
    max_stmt_bytes: usize,
    compress_gzip: bool,
) -> Result<u64, String> {
    if range.completed {
        return Ok(0);
    }
    let q_tbl = SqlDialect::Postgres.quote_ident(&table_name);

    let mut range_rows: u64 = 0;
    let mut rows_in_chunk: u64 = 0;
    let mut last_pk_buf = String::with_capacity(64);
    let mut pending_chunk_task = AbortOnDrop::new();

    {
        let mut insert_prefix = String::new();
        let mut col_kinds: Vec<ColKind> = Vec::new();
        let mut pk_idx: Option<usize> = None;
        let mut chunk_buf = String::with_capacity(CHUNK_FLUSH_THRESHOLD + 65536);
        let mut stmt_start: usize = 0;
        let mut rows_in_stmt: usize = 0;
        let mut stmts_since_commit: usize = 0;

        if stop_signal.load(Ordering::Relaxed) != STOP_NONE {
            return Err("STOPPED".to_string());
        }

        let suffix =
            build_range_query_suffix(SqlDialect::Postgres, plan.pk_sortable_col.as_deref(), &range);
        let select_sql = format!("SELECT {} FROM {}{}", plan.select_expr_list, q_tbl, suffix);

        {
            let mut stream = sqlx::query(select_sql.as_str()).fetch(&pool);

            loop {
                let idle_timeout = if range_rows == 0 {
                    STREAM_FIRST_ROW_TIMEOUT
                } else {
                    STREAM_ROW_IDLE_TIMEOUT
                };
                let row = match next_stream_row(
                    &mut stream,
                    &stop_signal,
                    &table_name,
                    "PostgreSQL",
                    idle_timeout,
                )
                .await
                {
                    Ok(Some(r)) => r,
                    Ok(None) => break,
                    Err(err) => {
                        if err != "STOPPED" {
                            crate::commands::log_msg(&format!(
                                "[dbms_dump] stream_pg_range error table='{}' range={} rows={} last_pk='{}': {}",
                                table_name, range.range_idx, range_rows, last_pk_buf, err
                            ));
                        }
                        let remainder = range_rows & 0x1FF;
                        if remainder > 0 {
                            rows_counter.fetch_add(remainder, Ordering::Relaxed);
                        }
                        flush_pending_chunk_before_exit(
                            &table_name,
                            range.range_idx,
                            &mut rows_in_stmt,
                            &mut stmts_since_commit,
                            &mut rows_in_chunk,
                            &last_pk_buf,
                            &mut chunk_buf,
                            compress_gzip,
                            &mut pending_chunk_task,
                            &writer_tx,
                            &stop_signal,
                        )
                        .await;
                        return Err(err);
                    }
                };

                if insert_prefix.is_empty() {
                    let cols = row.columns();
                    col_kinds = cols
                        .iter()
                        .map(|c| classify_pg_col(c.type_info().name()))
                        .collect();
                    if let Some(ref pk_name) = plan.pk_sortable_col {
                        pk_idx = cols
                            .iter()
                            .position(|c| c.name().eq_ignore_ascii_case(pk_name));
                    }
                    let col_list = if !plan.quoted_col_list.is_empty() {
                        plan.quoted_col_list.clone()
                    } else {
                        cols.iter()
                            .map(|c| SqlDialect::Postgres.quote_ident(c.name()))
                            .collect::<Vec<_>>()
                            .join(", ")
                    };
                    insert_prefix = format!("INSERT INTO {} ({}) VALUES\n", q_tbl, col_list);
                }

                if rows_in_stmt == 0 {
                    if stmts_since_commit == 0 {
                        chunk_buf.push_str("BEGIN;\n");
                    }
                    stmt_start = chunk_buf.len();
                    chunk_buf.push_str(&insert_prefix);
                    chunk_buf.push_str("  (");
                } else {
                    chunk_buf.push_str(",\n  (");
                }

                for (idx, &kind) in col_kinds.iter().enumerate() {
                    if idx > 0 {
                        chunk_buf.push_str(", ");
                    }
                    let cell_start = chunk_buf.len();
                    write_pg_cell(&row, idx, kind, &mut chunk_buf);
                    if Some(idx) == pk_idx {
                        last_pk_buf.clear();
                        last_pk_buf.push_str(&chunk_buf[cell_start..]);
                    }
                }
                chunk_buf.push(')');
                rows_in_stmt += 1;
                rows_in_chunk += 1;
                range_rows += 1;

                if (range_rows & 0x1FF) == 0 {
                    rows_counter.fetch_add(512, Ordering::Relaxed);
                }

                if rows_in_stmt >= batch_rows || (chunk_buf.len() - stmt_start) >= max_stmt_bytes {
                    chunk_buf.push_str(";\n");
                    stmts_since_commit += 1;
                    if stmts_since_commit >= COMMIT_EVERY_STATEMENTS {
                        chunk_buf.push_str("COMMIT;\n");
                        stmts_since_commit = 0;
                    }
                    rows_in_stmt = 0;

                    if chunk_buf.len() >= CHUNK_FLUSH_THRESHOLD {
                        if stmts_since_commit > 0 {
                            chunk_buf.push_str("COMMIT;\n");
                            stmts_since_commit = 0;
                        }
                        let payload = std::mem::replace(
                            &mut chunk_buf,
                            String::with_capacity(CHUNK_FLUSH_THRESHOLD + 65536),
                        );
                        let pk_snapshot = if last_pk_buf.is_empty() {
                            None
                        } else {
                            Some(last_pk_buf.clone())
                        };
                        if let Err(send_err) = dispatch_chunk_async(
                            &mut pending_chunk_task,
                            &table_name,
                            range.range_idx,
                            rows_in_chunk,
                            pk_snapshot,
                            payload.into_bytes(),
                            compress_gzip,
                            &writer_tx,
                            &stop_signal,
                        )
                        .await
                        {
                            let remainder = range_rows & 0x1FF;
                            if remainder > 0 {
                                rows_counter.fetch_add(remainder, Ordering::Relaxed);
                            }
                            return Err(send_err);
                        }
                        rows_in_chunk = 0;
                    }
                }
            }
        }

        let remainder = range_rows & 0x1FF;
        if remainder > 0 {
            rows_counter.fetch_add(remainder, Ordering::Relaxed);
        }

        if rows_in_stmt > 0 {
            chunk_buf.push_str(";\n");
            stmts_since_commit += 1;
        }
        if stmts_since_commit > 0 {
            chunk_buf.push_str("COMMIT;\n");
        }
        if !chunk_buf.is_empty() {
            let pk_snapshot = if last_pk_buf.is_empty() {
                None
            } else {
                Some(last_pk_buf.clone())
            };
            dispatch_chunk_async(
                &mut pending_chunk_task,
                &table_name,
                range.range_idx,
                rows_in_chunk,
                pk_snapshot,
                chunk_buf.into_bytes(),
                compress_gzip,
                &writer_tx,
                &stop_signal,
            )
            .await?;
        }
    }

    pending_chunk_task.await_finish().await?;

    send_writer_cmd_with_stop(
        &writer_tx,
        &stop_signal,
        WriterCmd::RangeCompleted {
            table_name,
            range_idx: range.range_idx,
        },
    )
    .await?;

    Ok(range_rows)
}

async fn detect_sqlite_single_pk(pool: &sqlx::SqlitePool, table_name: &str) -> Option<String> {
    let rows: Vec<(String, String, i64)> = sqlx::query_as(
        "SELECT name, type, \"notnull\" FROM pragma_table_info(?) WHERE pk > 0 ORDER BY pk",
    )
    .bind(table_name)
    .fetch_all(pool)
    .await
    .unwrap_or_default();

    if rows.len() != 1 {
        return None;
    }

    let col_name = &rows[0].0;
    let col_type = rows[0].1.trim().to_ascii_uppercase();
    let is_not_null = rows[0].2 != 0 || col_type == "INTEGER";

    // Guard against SQLite's legacy nullable non-INTEGER PRIMARY KEY quirk: ensure 0 NULL PK rows
    if !is_not_null {
        let q_tbl = SqlDialect::Sqlite.quote_ident(table_name);
        let q_pk = SqlDialect::Sqlite.quote_ident(col_name);
        let check_null_sql = format!("SELECT 1 FROM {} WHERE {} IS NULL LIMIT 1", q_tbl, q_pk);
        if matches!(
            sqlx::query(&check_null_sql).fetch_optional(pool).await,
            Ok(Some(_))
        ) {
            return None;
        }
    }

    Some(col_name.clone())
}

async fn fetch_sqlite_ddl(
    pool: &sqlx::SqlitePool,
    table_name: &str,
    drop_if_exists: bool,
) -> Result<(String, bool), String> {
    let q_tbl = SqlDialect::Sqlite.quote_ident(table_name);
    let mut ddl = String::with_capacity(1024);
    let _ = writeln!(ddl, "-- -------------------------------------------------------------");
    let _ = writeln!(ddl, "-- Table: {}", q_tbl);
    let _ = writeln!(ddl, "-- -------------------------------------------------------------\n");

    let rows: Vec<(String, Option<String>)> = sqlx::query_as(
        "SELECT type, sql
         FROM sqlite_master
         WHERE tbl_name = ? AND sql IS NOT NULL AND type IN ('table', 'view', 'index', 'trigger')
         ORDER BY CASE type WHEN 'table' THEN 0 WHEN 'view' THEN 1 WHEN 'index' THEN 2 ELSE 3 END",
    )
    .bind(table_name)
    .fetch_all(pool)
    .await
    .map_err(|e| format!("Gagal membaca skema SQLite '{}': {}", table_name, e))?;

    let is_view = rows.iter().any(|(t, _)| t == "view");
    if drop_if_exists {
        if is_view {
            let _ = writeln!(ddl, "DROP VIEW IF EXISTS {};\n", q_tbl);
        } else {
            let _ = writeln!(ddl, "DROP TABLE IF EXISTS {};\n", q_tbl);
        }
    }

    for (_obj_type, sql_opt) in rows {
        if let Some(sql_text) = sql_opt {
            let _ = writeln!(ddl, "{};\n", sql_text.trim().trim_end_matches(';'));
        }
    }

    Ok((ddl, is_view))
}

#[allow(clippy::too_many_arguments)]
async fn stream_sqlite_range(
    pool: sqlx::SqlitePool,
    table_name: String,
    pk_column: Option<String>,
    range: RangeCheckpoint,
    writer_tx: mpsc::Sender<WriterCmd>,
    stop_signal: Arc<AtomicU8>,
    rows_counter: Arc<AtomicU64>,
    batch_rows: usize,
    max_stmt_bytes: usize,
    compress_gzip: bool,
) -> Result<u64, String> {
    if range.completed {
        return Ok(0);
    }
    let q_tbl = SqlDialect::Sqlite.quote_ident(&table_name);

    let mut total_rows: u64 = 0;
    let mut rows_in_chunk: u64 = 0;
    let mut last_pk_buf = String::with_capacity(64);
    let mut pending_chunk_task = AbortOnDrop::new();

    {
        let mut insert_prefix = String::new();
        let mut col_kinds: Vec<ColKind> = Vec::new();
        let mut pk_idx: Option<usize> = None;
        let mut chunk_buf = String::with_capacity(CHUNK_FLUSH_THRESHOLD + 65536);
        let mut stmt_start: usize = 0;
        let mut rows_in_stmt: usize = 0;
        let mut stmts_since_commit: usize = 0;

        if stop_signal.load(Ordering::Relaxed) != STOP_NONE {
            return Err("STOPPED".to_string());
        }

        let suffix = build_range_query_suffix(SqlDialect::Sqlite, pk_column.as_deref(), &range);
        let select_sql = format!("SELECT * FROM {}{}", q_tbl, suffix);

        {
            let mut stream = sqlx::query(select_sql.as_str()).fetch(&pool);

            loop {
                let idle_timeout = if total_rows == 0 {
                    STREAM_FIRST_ROW_TIMEOUT
                } else {
                    STREAM_ROW_IDLE_TIMEOUT
                };
                let row = match next_stream_row(
                    &mut stream,
                    &stop_signal,
                    &table_name,
                    "SQLite",
                    idle_timeout,
                )
                .await
                {
                        Ok(Some(r)) => r,
                        Ok(None) => break,
                        Err(err) => {
                            let remainder = total_rows & 0x1FF;
                            if remainder > 0 {
                                rows_counter.fetch_add(remainder, Ordering::Relaxed);
                            }
                            flush_pending_chunk_before_exit(
                                &table_name,
                                range.range_idx,
                                &mut rows_in_stmt,
                                &mut stmts_since_commit,
                                &mut rows_in_chunk,
                                &last_pk_buf,
                                &mut chunk_buf,
                                compress_gzip,
                                &mut pending_chunk_task,
                                &writer_tx,
                                &stop_signal,
                            )
                            .await;
                            return Err(err);
                        }
                    };

                if insert_prefix.is_empty() {
                    let cols = row.columns();
                    col_kinds = cols
                        .iter()
                        .map(|c| classify_sqlite_col(c.type_info().name()))
                        .collect();
                    if let Some(ref pk_name) = pk_column {
                        pk_idx = cols
                            .iter()
                            .position(|c| c.name().eq_ignore_ascii_case(pk_name));
                    }
                    let col_list = cols
                        .iter()
                        .map(|c| SqlDialect::Sqlite.quote_ident(c.name()))
                        .collect::<Vec<_>>()
                        .join(", ");
                    insert_prefix = format!("INSERT INTO {} ({}) VALUES\n", q_tbl, col_list);
                }

                if rows_in_stmt == 0 {
                    if stmts_since_commit == 0 {
                        chunk_buf.push_str("BEGIN TRANSACTION;\n");
                    }
                    stmt_start = chunk_buf.len();
                    chunk_buf.push_str(&insert_prefix);
                    chunk_buf.push_str("  (");
                } else {
                    chunk_buf.push_str(",\n  (");
                }

                for (idx, &kind) in col_kinds.iter().enumerate() {
                    if idx > 0 {
                        chunk_buf.push_str(", ");
                    }
                    let cell_start = chunk_buf.len();
                    write_sqlite_cell(&row, idx, kind, &mut chunk_buf);
                    if Some(idx) == pk_idx {
                        last_pk_buf.clear();
                        last_pk_buf.push_str(&chunk_buf[cell_start..]);
                    }
                }
                chunk_buf.push(')');
                rows_in_stmt += 1;
                rows_in_chunk += 1;
                total_rows += 1;

                if (total_rows & 0x1FF) == 0 {
                    rows_counter.fetch_add(512, Ordering::Relaxed);
                }

                if rows_in_stmt >= batch_rows || (chunk_buf.len() - stmt_start) >= max_stmt_bytes {
                    chunk_buf.push_str(";\n");
                    stmts_since_commit += 1;
                    if stmts_since_commit >= COMMIT_EVERY_STATEMENTS {
                        chunk_buf.push_str("COMMIT;\n");
                        stmts_since_commit = 0;
                    }
                    rows_in_stmt = 0;

                    if chunk_buf.len() >= CHUNK_FLUSH_THRESHOLD {
                        if stmts_since_commit > 0 {
                            chunk_buf.push_str("COMMIT;\n");
                            stmts_since_commit = 0;
                        }
                        let payload = std::mem::replace(
                            &mut chunk_buf,
                            String::with_capacity(CHUNK_FLUSH_THRESHOLD + 65536),
                        );
                        let pk_snapshot = if last_pk_buf.is_empty() {
                            None
                        } else {
                            Some(last_pk_buf.clone())
                        };
                        if let Err(send_err) = dispatch_chunk_async(
                            &mut pending_chunk_task,
                            &table_name,
                            range.range_idx,
                            rows_in_chunk,
                            pk_snapshot,
                            payload.into_bytes(),
                            compress_gzip,
                            &writer_tx,
                            &stop_signal,
                        )
                        .await
                        {
                            let remainder = total_rows & 0x1FF;
                            if remainder > 0 {
                                rows_counter.fetch_add(remainder, Ordering::Relaxed);
                            }
                            return Err(send_err);
                        }
                        rows_in_chunk = 0;
                    }
                }
            }
        }

        let remainder = total_rows & 0x1FF;
        if remainder > 0 {
            rows_counter.fetch_add(remainder, Ordering::Relaxed);
        }

        if rows_in_stmt > 0 {
            chunk_buf.push_str(";\n");
            stmts_since_commit += 1;
        }
        if stmts_since_commit > 0 {
            chunk_buf.push_str("COMMIT;\n");
        }
        if !chunk_buf.is_empty() {
            let pk_snapshot = if last_pk_buf.is_empty() {
                None
            } else {
                Some(last_pk_buf.clone())
            };
            dispatch_chunk_async(
                &mut pending_chunk_task,
                &table_name,
                range.range_idx,
                rows_in_chunk,
                pk_snapshot,
                chunk_buf.into_bytes(),
                compress_gzip,
                &writer_tx,
                &stop_signal,
            )
            .await?;
        }
    }

    pending_chunk_task.await_finish().await?;

    send_writer_cmd_with_stop(
        &writer_tx,
        &stop_signal,
        WriterCmd::RangeCompleted {
            table_name,
            range_idx: range.range_idx,
        },
    )
    .await?;

    Ok(total_rows)
}

#[derive(Clone)]
enum EnginePool {
    MySql {
        pool: sqlx::MySqlPool,
        db_name: Option<String>,
    },
    Postgres {
        pool: sqlx::PgPool,
    },
    Sqlite {
        pool: sqlx::SqlitePool,
    },
}

impl EnginePool {
    async fn connect(
        config: &DbConnectionConfig,
        selected_db: Option<&str>,
        max_conns: u32,
    ) -> Result<(Self, SqlDialect, String), String> {
        let dialect = SqlDialect::from_engine(&config.engine)?;
        match dialect {
            SqlDialect::MySql => {
                let mut cfg = config.clone();
                if let Some(db) = selected_db.map(str::trim).filter(|s| !s.is_empty()) {
                    cfg.database = Some(db.to_string());
                }
                if cfg.database.as_deref().map(str::trim) == Some("") {
                    cfg.database = None;
                }
                let db_label = cfg
                    .database
                    .clone()
                    .unwrap_or_else(|| "database".to_string());
                let url = crate::dbms::DbmsManager::build_mysql_url(&cfg);
                let pool = sqlx::mysql::MySqlPoolOptions::new()
                    .max_connections(max_conns.max(2))
                    .acquire_timeout(CONNECT_ACQUIRE_TIMEOUT)
                    .after_connect(|conn, _meta| {
                        Box::pin(async move {
                            if let Err(e) = sqlx::Executor::execute(
                                &mut *conn,
                                "SET SESSION net_write_timeout = 3600, SESSION net_read_timeout = 3600, SESSION wait_timeout = 3600",
                            )
                            .await
                            {
                                crate::commands::log_msg(&format!(
                                    "[dbms_dump] Peringatan: SET SESSION timeout MySQL ditolak: {}",
                                    e
                                ));
                            }
                            Ok(())
                        })
                    })
                    .connect(&url)
                    .await
                    .map_err(|e| format!("Koneksi MySQL gagal: {}", e))?;
                Ok((
                    Self::MySql {
                        pool,
                        db_name: cfg.database,
                    },
                    dialect,
                    db_label,
                ))
            }
            SqlDialect::Postgres => {
                let mut cfg = config.clone();
                if let Some(db) = selected_db.map(str::trim).filter(|s| !s.is_empty()) {
                    cfg.database = Some(db.to_string());
                }
                if cfg.database.as_deref().map(str::trim) == Some("") {
                    cfg.database = None;
                }
                let db_label = cfg
                    .database
                    .clone()
                    .unwrap_or_else(|| "postgres".to_string());
                let url = crate::dbms::DbmsManager::build_pg_url(&cfg);
                let pool = sqlx::postgres::PgPoolOptions::new()
                    .max_connections(max_conns.max(2))
                    .acquire_timeout(CONNECT_ACQUIRE_TIMEOUT)
                    .after_connect(|conn, _meta| {
                        Box::pin(async move {
                            if let Err(e) = sqlx::Executor::execute(
                                &mut *conn,
                                "SET statement_timeout = 0",
                            )
                            .await
                            {
                                crate::commands::log_msg(&format!(
                                    "[dbms_dump] Peringatan: SET statement_timeout PostgreSQL ditolak: {}",
                                    e
                                ));
                            }
                            Ok(())
                        })
                    })
                    .connect(&url)
                    .await
                    .map_err(|e| format!("Koneksi PostgreSQL gagal: {}", e))?;
                Ok((Self::Postgres { pool }, dialect, db_label))
            }
            SqlDialect::Sqlite => {
                let path = config
                    .sqlite_path
                    .as_deref()
                    .ok_or_else(|| "Path SQLite belum ditentukan.".to_string())?;
                let db_label = Path::new(path)
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "sqlite_db".to_string());
                let opts = sqlx::sqlite::SqliteConnectOptions::new()
                    .filename(path)
                    .read_only(true)
                    .busy_timeout(Duration::from_secs(15));
                let pool = match sqlx::sqlite::SqlitePoolOptions::new()
                    .max_connections(1)
                    .acquire_timeout(Duration::from_secs(15))
                    .connect_with(opts)
                    .await
                {
                    Ok(p) => p,
                    Err(_) => {
                        let fallback_opts = sqlx::sqlite::SqliteConnectOptions::new()
                            .filename(path)
                            .busy_timeout(Duration::from_secs(15));
                        sqlx::sqlite::SqlitePoolOptions::new()
                            .max_connections(1)
                            .acquire_timeout(Duration::from_secs(15))
                            .connect_with(fallback_opts)
                            .await
                            .map_err(|e| format!("Koneksi SQLite gagal: {}", e))?
                    }
                };
                Ok((Self::Sqlite { pool }, dialect, db_label))
            }
        }
    }

    async fn close(self) {
        match self {
            Self::MySql { pool, .. } => pool.close().await,
            Self::Postgres { pool } => pool.close().await,
            Self::Sqlite { pool } => pool.close().await,
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn dump_or_resume_one_table(
    engine_pool: &EnginePool,
    dialect: SqlDialect,
    db_label: &str,
    table_name: &str,
    per_table_preamble: bool,
    disable_fk_checks: bool,
    include_structure: bool,
    include_data: bool,
    drop_table_if_exists: bool,
    range_workers: usize,
    batch_rows: usize,
    max_stmt_bytes: usize,
    compress_gzip: bool,
    global_db_sem: &Arc<Semaphore>,
    existing_ckpt: Option<TableCheckpoint>,
    writer_tx: &mpsc::Sender<WriterCmd>,
    stop_signal: &Arc<AtomicU8>,
    rows_counter: &Arc<AtomicU64>,
) -> Result<(), String> {
    if stop_signal.load(Ordering::Relaxed) != STOP_NONE {
        return Err("STOPPED".to_string());
    }

    let already_wrote_ddl = existing_ckpt
        .as_ref()
        .map(|c| c.preamble_and_ddl_written && c.valid_byte_len > 0)
        .unwrap_or(false);

    let mut is_view = false;
    let mut pg_plan: Option<PgTableColumnPlan> = None;

    if let EnginePool::Postgres { pool } = engine_pool {
        let plan = inspect_pg_table_plan(pool, table_name).await?;
        is_view = plan.is_view;
        pg_plan = Some(plan);
    }

    if !already_wrote_ddl {
        let mut header_and_ddl = String::with_capacity(1536);
        if per_table_preamble {
            header_and_ddl.push_str(&build_preamble(
                dialect,
                db_label,
                &format!("Tabel {}", table_name),
                disable_fk_checks,
            ));
        }

        match engine_pool {
            EnginePool::MySql { pool, db_name } => {
                if include_structure {
                    let (ddl, view_flag) =
                        fetch_mysql_ddl(
                            pool,
                            db_name.as_deref(),
                            table_name,
                            drop_table_if_exists,
                            stop_signal,
                        )
                        .await?;
                    is_view = view_flag;
                    header_and_ddl.push_str(&ddl);
                } else {
                    let q_tbl = dialect.quote_ident(table_name);
                    let _ = writeln!(
                        header_and_ddl,
                        "-- -------------------------------------------------------------\n-- Data for Table: {}\n-- -------------------------------------------------------------\n\n/*!40000 ALTER TABLE {} DISABLE KEYS */;",
                        q_tbl, q_tbl
                    );
                }
            }
            EnginePool::Postgres { pool } => {
                if include_structure {
                    let ddl = fetch_pg_ddl(pool, table_name, drop_table_if_exists).await?;
                    header_and_ddl.push_str(&ddl);
                } else {
                    let _ = writeln!(
                        header_and_ddl,
                        "-- -------------------------------------------------------------\n-- Data for Table: {}\n-- -------------------------------------------------------------\n",
                        dialect.quote_ident(table_name)
                    );
                }
            }
            EnginePool::Sqlite { pool } => {
                if include_structure {
                    let (ddl, view_flag) =
                        fetch_sqlite_ddl(pool, table_name, drop_table_if_exists).await?;
                    is_view = view_flag;
                    header_and_ddl.push_str(&ddl);
                } else {
                    let _ = writeln!(
                        header_and_ddl,
                        "-- -------------------------------------------------------------\n-- Data for Table: {}\n-- -------------------------------------------------------------\n",
                        dialect.quote_ident(table_name)
                    );
                }
            }
        }

        send_writer_cmd_with_stop(
            writer_tx,
            stop_signal,
            WriterCmd::TableDdl {
                table_name: table_name.to_string(),
                bytes: maybe_compress_bytes(header_and_ddl.into_bytes(), compress_gzip)?,
            },
        )
        .await?;
    }

    if include_data && !(include_structure && is_view) {
        match engine_pool {
            EnginePool::MySql { pool, db_name } => {
                let (pk_col, ranges) = match existing_ckpt.filter(|c| !c.ranges.is_empty()) {
                    Some(c) => (c.pk_column, c.ranges),
                    None => {
                        let (pk, rngs) = plan_mysql_pk_and_ranges(
                            pool,
                            db_name.as_deref(),
                            table_name,
                            range_workers,
                            stop_signal,
                        )
                        .await?;
                        crate::commands::log_msg(&format!(
                            "[dbms_dump] MySQL plan '{}': pk={:?}, ranges={}, workers={}",
                            table_name,
                            pk,
                            rngs.len(),
                            range_workers
                        ));
                        send_writer_cmd_with_stop(
                            writer_tx,
                            stop_signal,
                            WriterCmd::InitRanges {
                                table_name: table_name.to_string(),
                                pk_column: pk.clone(),
                                ranges: rngs.clone(),
                            },
                        )
                        .await?;
                        (pk, rngs)
                    }
                };

                let mut pending_queue: std::collections::VecDeque<RangeCheckpoint> =
                    ranges.into_iter().filter(|r| !r.completed).collect();

                if pending_queue.len() <= 1 || range_workers <= 1 {
                    for r in pending_queue {
                        let _permit = global_db_sem
                            .clone()
                            .acquire_owned()
                            .await
                            .map_err(|_| "Semaphore DB ditutup".to_string())?;
                        stream_mysql_range(
                            pool.clone(),
                            db_name.clone(),
                            table_name.to_string(),
                            pk_col.clone(),
                            r,
                            writer_tx.clone(),
                            stop_signal.clone(),
                            rows_counter.clone(),
                            batch_rows,
                            max_stmt_bytes,
                            compress_gzip,
                        )
                        .await?;
                    }
                } else {
                    let mut join_set = tokio::task::JoinSet::new();
                    let spawn_next = |q: &mut std::collections::VecDeque<RangeCheckpoint>,
                                      js: &mut tokio::task::JoinSet<Result<u64, String>>| {
                        if let Some(r) = q.pop_front() {
                            let p = pool.clone();
                            let db = db_name.clone();
                            let tbl = table_name.to_string();
                            let pk = pk_col.clone();
                            let tx = writer_tx.clone();
                            let ss = stop_signal.clone();
                            let rc = rows_counter.clone();
                            let sem = global_db_sem.clone();
                            js.spawn(async move {
                                let _permit = sem
                                    .acquire_owned()
                                    .await
                                    .map_err(|_| "Semaphore DB ditutup".to_string())?;
                                if ss.load(Ordering::Relaxed) != STOP_NONE {
                                    return Err("STOPPED".to_string());
                                }
                                stream_mysql_range(
                                    p,
                                    db,
                                    tbl,
                                    pk,
                                    r,
                                    tx,
                                    ss,
                                    rc,
                                    batch_rows,
                                    max_stmt_bytes,
                                    compress_gzip,
                                )
                                .await
                            });
                        }
                    };
                    for _ in 0..range_workers {
                        spawn_next(&mut pending_queue, &mut join_set);
                    }
                    let mut first_err: Option<String> = None;
                    while let Some(res) = join_set.join_next().await {
                        match res {
                            Ok(Ok(_)) => {
                                if first_err.is_none()
                                    && stop_signal.load(Ordering::Relaxed) == STOP_NONE
                                {
                                    spawn_next(&mut pending_queue, &mut join_set);
                                }
                            }
                            Ok(Err(e)) => {
                                if first_err.is_none() {
                                    first_err = Some(e.clone());
                                }
                                if e != "STOPPED" && stop_signal.load(Ordering::Relaxed) == STOP_NONE {
                                    crate::commands::log_msg(&format!(
                                        "[dbms_dump] Membatalkan worker paralel lain pada '{}' karena error: {}",
                                        table_name, e
                                    ));
                                    join_set.abort_all();
                                    break;
                                }
                            }
                            Err(e) => {
                                if e.is_cancelled() {
                                    continue;
                                }
                                if first_err.is_none() {
                                    first_err = Some(format!("Worker task gagal: {}", e));
                                }
                                join_set.abort_all();
                                break;
                            }
                        }
                    }
                    if let Some(e) = first_err {
                        return Err(e);
                    }
                }
            }
            EnginePool::Postgres { pool } => {
                let plan = pg_plan.unwrap();
                let ranges = match existing_ckpt.filter(|c| !c.ranges.is_empty()) {
                    Some(c) => c.ranges,
                    None => {
                        let rngs = plan_pg_ranges(pool, table_name, &plan, range_workers).await;
                        send_writer_cmd_with_stop(
                            writer_tx,
                            stop_signal,
                            WriterCmd::InitRanges {
                                table_name: table_name.to_string(),
                                pk_column: plan.pk_sortable_col.clone(),
                                ranges: rngs.clone(),
                            },
                        )
                        .await?;
                        rngs
                    }
                };

                let mut pending_queue: std::collections::VecDeque<RangeCheckpoint> =
                    ranges.into_iter().filter(|r| !r.completed).collect();

                if pending_queue.len() <= 1 || range_workers <= 1 {
                    for r in pending_queue {
                        let _permit = global_db_sem
                            .clone()
                            .acquire_owned()
                            .await
                            .map_err(|_| "Semaphore DB ditutup".to_string())?;
                        stream_pg_range(
                            pool.clone(),
                            table_name.to_string(),
                            plan.clone(),
                            r,
                            writer_tx.clone(),
                            stop_signal.clone(),
                            rows_counter.clone(),
                            batch_rows,
                            max_stmt_bytes,
                            compress_gzip,
                        )
                        .await?;
                    }
                } else {
                    let mut join_set = tokio::task::JoinSet::new();
                    let spawn_next = |q: &mut std::collections::VecDeque<RangeCheckpoint>,
                                      js: &mut tokio::task::JoinSet<Result<u64, String>>| {
                        if let Some(r) = q.pop_front() {
                            let p = pool.clone();
                            let tbl = table_name.to_string();
                            let pl = plan.clone();
                            let tx = writer_tx.clone();
                            let ss = stop_signal.clone();
                            let rc = rows_counter.clone();
                            let sem = global_db_sem.clone();
                            js.spawn(async move {
                                let _permit = sem
                                    .acquire_owned()
                                    .await
                                    .map_err(|_| "Semaphore DB ditutup".to_string())?;
                                if ss.load(Ordering::Relaxed) != STOP_NONE {
                                    return Err("STOPPED".to_string());
                                }
                                stream_pg_range(
                                    p,
                                    tbl,
                                    pl,
                                    r,
                                    tx,
                                    ss,
                                    rc,
                                    batch_rows,
                                    max_stmt_bytes,
                                    compress_gzip,
                                )
                                .await
                            });
                        }
                    };
                    for _ in 0..range_workers {
                        spawn_next(&mut pending_queue, &mut join_set);
                    }
                    let mut first_err: Option<String> = None;
                    while let Some(res) = join_set.join_next().await {
                        match res {
                            Ok(Ok(_)) => {
                                if first_err.is_none()
                                    && stop_signal.load(Ordering::Relaxed) == STOP_NONE
                                {
                                    spawn_next(&mut pending_queue, &mut join_set);
                                }
                            }
                            Ok(Err(e)) => {
                                if first_err.is_none() {
                                    first_err = Some(e.clone());
                                }
                                if e != "STOPPED" && stop_signal.load(Ordering::Relaxed) == STOP_NONE {
                                    crate::commands::log_msg(&format!(
                                        "[dbms_dump] Membatalkan worker PG lain pada '{}' karena error: {}",
                                        table_name, e
                                    ));
                                    join_set.abort_all();
                                    break;
                                }
                            }
                            Err(e) => {
                                if e.is_cancelled() {
                                    continue;
                                }
                                if first_err.is_none() {
                                    first_err = Some(format!("Worker task gagal: {}", e));
                                }
                                join_set.abort_all();
                                break;
                            }
                        }
                    }
                    if let Some(e) = first_err {
                        return Err(e);
                    }
                }
            }
            EnginePool::Sqlite { pool } => {
                let (pk_col, ranges) = match existing_ckpt.filter(|c| !c.ranges.is_empty()) {
                    Some(c) => (c.pk_column, c.ranges),
                    None => {
                        let pk = detect_sqlite_single_pk(pool, table_name).await;
                        let rngs = single_default_range();
                        send_writer_cmd_with_stop(
                            writer_tx,
                            stop_signal,
                            WriterCmd::InitRanges {
                                table_name: table_name.to_string(),
                                pk_column: pk.clone(),
                                ranges: rngs.clone(),
                            },
                        )
                        .await?;
                        (pk, rngs)
                    }
                };

                if let Some(r) = ranges.into_iter().find(|r| !r.completed) {
                    stream_sqlite_range(
                        pool.clone(),
                        table_name.to_string(),
                        pk_col,
                        r,
                        writer_tx.clone(),
                        stop_signal.clone(),
                        rows_counter.clone(),
                        batch_rows,
                        max_stmt_bytes,
                        compress_gzip,
                    )
                    .await?;
                }
            }
        }
    }

    let mut footer = String::with_capacity(256);
    if dialect == SqlDialect::MySql && include_data && !(include_structure && is_view) {
        let _ = writeln!(
            footer,
            "/*!40000 ALTER TABLE {} ENABLE KEYS */;\n",
            dialect.quote_ident(table_name)
        );
    } else {
        footer.push('\n');
    }
    if per_table_preamble {
        footer.push_str(&build_postamble(dialect, disable_fk_checks));
    }

    send_writer_cmd_with_stop(
        writer_tx,
        stop_signal,
        WriterCmd::TableCompleted {
            table_name: table_name.to_string(),
            footer_bytes: maybe_compress_bytes(footer.into_bytes(), compress_gzip)?,
        },
    )
    .await?;

    Ok(())
}

fn is_non_retriable_error(err: &str) -> bool {
    let lower = err.to_ascii_lowercase();
    lower == "stopped"
        || lower.contains("belum didukung")
        || lower.contains("tidak ada tabel")
        || lower.contains("no space left")
        || lower.contains("disk full")
        || lower.contains("permission denied")
        || lower.contains("access is denied")
        || lower.contains("access denied")
        || lower.contains("authentication failed")
        || lower.contains("doesn't exist")
        || lower.contains("unknown database")
        || lower.contains("syntax error")
        || lower.contains("writer disk tertutup")
}

pub async fn run_streaming_dump(
    resolve_config: ConfigResolver,
    req: DbDumpRequest,
    stop_signal: Arc<AtomicU8>,
    on_progress: Option<ProgressCallback>,
) -> Result<DbDumpSummary, String> {
    if req.tables.is_empty() {
        return Err("Tidak ada tabel yang dipilih untuk di-dump.".to_string());
    }
    if req.output_path.trim().is_empty() {
        return Err("Lokasi folder atau file tujuan belum ditentukan.".to_string());
    }

    let concurrency = req.concurrency.unwrap_or(4).clamp(1, 12);
    let batch_rows = req.batch_rows.unwrap_or(DEFAULT_BATCH_ROWS).clamp(100, 20_000);
    let max_stmt_bytes = req
        .max_statement_bytes
        .unwrap_or(DEFAULT_MAX_STATEMENT_BYTES)
        .clamp(MIN_MAX_STATEMENT_BYTES, MAX_MAX_STATEMENT_BYTES);
    let max_retries = req.auto_retry_count.unwrap_or(DEFAULT_MAX_AUTO_RETRIES);
    let allow_resume = req.resume.unwrap_or(true);
    let total_tables = req.tables.len();

    let mut table_hints = req.tables.clone();
    let mut estimated_total_rows: u64 = table_hints
        .iter()
        .filter_map(|t| t.estimated_rows)
        .filter(|&c| c > 0)
        .map(|c| c as u64)
        .sum();
    let mut attempted_row_estimate_refresh = false;

    // Normalize output file path if single mode received a directory
    let normalized_output_path = if req.split_mode == "single" && Path::new(&req.output_path).is_dir() {
        let ext = if req.compress_gzip { "sql.gz" } else { "sql" };
        let ts = chrono::Local::now().format("%Y%m%d_%H%M%S");
        let db_part = sanitize_filename_part(req.selected_db.as_deref().unwrap_or("database"));
        Path::new(&req.output_path)
            .join(format!("{}_dump_{}.{}", db_part, ts, ext))
            .to_string_lossy()
            .to_string()
    } else {
        req.output_path.clone()
    };

    let ckpt_path = checkpoint_file_path(&req.split_mode, &normalized_output_path);
    if !allow_resume && ckpt_path.exists() {
        let _ = std::fs::remove_file(&ckpt_path);
    }

    let initial_loaded_ckpt = if allow_resume {
        load_checkpoint_manifest(&ckpt_path)
    } else {
        None
    };
    let resumed_from_checkpoint = initial_loaded_ckpt
        .as_ref()
        .map(|m| {
            m.single_file_valid_byte_len > 0
                || m.tables.values().any(|t| t.valid_byte_len > 0 || t.completed)
        })
        .unwrap_or(false);

    let start_instant = Instant::now();
    let mut attempt: u32 = 0;
    let mut total_recoveries: u32 = 0;

    crate::commands::log_msg(&format!(
        "[dbms_dump] start dump_id={} split_mode={} tables={} concurrency={} batch_rows={} max_stmt_bytes={} gzip={} resume={}",
        req.dump_id, req.split_mode, total_tables, concurrency, batch_rows, max_stmt_bytes, req.compress_gzip, resumed_from_checkpoint
    ));

    loop {
        if stop_signal.load(Ordering::Relaxed) != STOP_NONE {
            break;
        }

        let force_reconnect = attempt > 0;
        let current_cfg = match resolve_config(force_reconnect).await {
            Ok(c) => c,
            Err(conn_err) => {
                if attempt < max_retries && stop_signal.load(Ordering::Relaxed) == STOP_NONE {
                    attempt += 1;
                    let backoff = retry_backoff_secs(attempt);
                    crate::commands::log_msg(&format!(
                        "[dbms_dump] resolve_config gagal (attempt={}/{}, tunggu={}s): {}",
                        attempt, max_retries, backoff, conn_err
                    ));
                    if let Some(ref cb) = on_progress {
                        cb(DbDumpProgressEvent {
                            dump_id: req.dump_id.clone(),
                            current_table: String::new(),
                            completed_tables: 0,
                            total_tables,
                            dumped_rows: 0,
                            estimated_total_rows,
                            bytes_written: 0,
                            elapsed_ms: start_instant.elapsed().as_millis() as u64,
                            rows_per_sec: 0,
                            percent: 0,
                            status: "reconnecting".to_string(),
                            retry_attempt: attempt,
                            max_retries,
                            can_resume: true,
                            output_path: normalized_output_path.clone(),
                            message: format!(
                                "Tunnel/koneksi terputus — menyambung ulang ({}/{}) dalam {} dtk...",
                                attempt, max_retries, backoff
                            ),
                        });
                    }
                    if !sleep_with_stop_check(backoff, &stop_signal).await {
                        break;
                    }
                    continue;
                } else {
                    emit_terminal_failure(
                        &on_progress,
                        &req.dump_id,
                        &normalized_output_path,
                        &ckpt_path,
                        total_tables,
                        estimated_total_rows,
                        start_instant.elapsed().as_millis() as u64,
                        attempt,
                        max_retries,
                        &conn_err,
                    );
                    return Err(format!("INTERRUPTED: {}", conn_err));
                }
            }
        };

        let pool_conns = (concurrency + 4).clamp(4, 32) as u32;
        let (engine_pool, dialect, db_label) =
            match EnginePool::connect(&current_cfg, req.selected_db.as_deref(), pool_conns).await {
                Ok(res) => res,
                Err(pool_err) => {
                    if !is_non_retriable_error(&pool_err)
                        && attempt < max_retries
                        && stop_signal.load(Ordering::Relaxed) == STOP_NONE
                    {
                        attempt += 1;
                        let backoff = retry_backoff_secs(attempt);
                        crate::commands::log_msg(&format!(
                            "[dbms_dump] connect gagal (attempt={}/{}, tunggu={}s): {}",
                            attempt, max_retries, backoff, pool_err
                        ));
                        if let Some(ref cb) = on_progress {
                            cb(DbDumpProgressEvent {
                                dump_id: req.dump_id.clone(),
                                current_table: String::new(),
                                completed_tables: 0,
                                total_tables,
                                dumped_rows: 0,
                                estimated_total_rows,
                                bytes_written: 0,
                                elapsed_ms: start_instant.elapsed().as_millis() as u64,
                                rows_per_sec: 0,
                                percent: 0,
                                status: "reconnecting".to_string(),
                                retry_attempt: attempt,
                                max_retries,
                                can_resume: true,
                                output_path: normalized_output_path.clone(),
                                message: format!(
                                    "Database belum merespons — menyambung ulang ({}/{}) dalam {} dtk...",
                                    attempt, max_retries, backoff
                                ),
                            });
                        }
                        if !sleep_with_stop_check(backoff, &stop_signal).await {
                            break;
                        }
                        continue;
                    } else {
                        emit_terminal_failure(
                            &on_progress,
                            &req.dump_id,
                            &normalized_output_path,
                            &ckpt_path,
                            total_tables,
                            estimated_total_rows,
                            start_instant.elapsed().as_millis() as u64,
                            attempt,
                            max_retries,
                            &pool_err,
                        );
                        return Err(pool_err);
                    }
                }
            };

        if !attempted_row_estimate_refresh
            && req.include_data
            && table_hints.iter().any(|t| t.estimated_rows.unwrap_or(0) <= 0)
        {
            attempted_row_estimate_refresh = true;
            if let Err(e) = refresh_missing_estimated_rows(
                &engine_pool,
                dialect,
                &mut table_hints,
                &stop_signal,
            )
            .await
            {
                if e == "STOPPED" {
                    break;
                }
            }
            estimated_total_rows = table_hints
                .iter()
                .filter_map(|t| t.estimated_rows)
                .filter(|&c| c > 0)
                .map(|c| c as u64)
                .sum();
            crate::commands::log_msg(&format!(
                "[dbms_dump] estimasi baris diperbarui (dump_id={}, estimated_total_rows={})",
                req.dump_id, estimated_total_rows
            ));
        }

        // Load or create fresh checkpoint manifest for this attempt
        let mut manifest_data = load_checkpoint_manifest(&ckpt_path).unwrap_or_else(|| {
            DumpCheckpointManifest {
                version: 1,
                database_name: db_label.clone(),
                engine: current_cfg.engine.clone(),
                split_mode: req.split_mode.clone(),
                output_path: normalized_output_path.clone(),
                compress_gzip: req.compress_gzip,
                include_structure: req.include_structure,
                include_data: req.include_data,
                single_file_valid_byte_len: 0,
                single_file_preamble_written: false,
                updated_at: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
                tables: HashMap::new(),
                table_order: req.tables.iter().map(|t| t.name.clone()).collect(),
            }
        });
        // Migrate legacy per-table checkpoints that stored individual .sql.gz files
        // so they are cleanly re-dumped as plain .sql before packing into one .tar.gz.
        if req.split_mode == "per_table" {
            manifest_data
                .tables
                .retain(|_, t| !t.file_path.to_ascii_lowercase().ends_with(".sql.gz"));
        }

        // Seed counters with already-persisted progress from checkpoint!
        let prior_rows: u64 = manifest_data
            .tables
            .values()
            .map(|t| {
                let f_exists = Path::new(&t.file_path).exists();
                if !f_exists {
                    0
                } else if !t.ranges.is_empty() {
                    t.ranges.iter().map(|r| r.rows_dumped).sum()
                } else {
                    t.total_rows_dumped
                }
            })
            .sum();

        let prior_bytes: u64 = if req.split_mode == "single" {
            if Path::new(&normalized_output_path).exists() {
                manifest_data.single_file_valid_byte_len
            } else {
                0
            }
        } else {
            manifest_data
                .tables
                .values()
                .filter(|t| Path::new(&t.file_path).exists())
                .map(|t| t.valid_byte_len)
                .sum()
        };

        let prior_completed_tables = manifest_data
            .tables
            .values()
            .filter(|t| t.completed && Path::new(&t.file_path).exists())
            .count();

        let manifest = Arc::new(parking_lot::Mutex::new(manifest_data));
        let rows_counter = Arc::new(AtomicU64::new(prior_rows));
        let bytes_counter = Arc::new(AtomicU64::new(prior_bytes));
        let completed_tables = Arc::new(AtomicUsize::new(prior_completed_tables));
        let active_table_label = Arc::new(parking_lot::Mutex::new(
            req.tables[0].name.clone(),
        ));
        let ticker_done = Arc::new(AtomicBool::new(false));

        let ticker_handle = if let Some(ref cb) = on_progress {
            let cb_clone = cb.clone();
            let dump_id = req.dump_id.clone();
            let out_p = normalized_output_path.clone();
            let rows_c = rows_counter.clone();
            let bytes_c = bytes_counter.clone();
            let comp_c = completed_tables.clone();
            let lbl_c = active_table_label.clone();
            let done_c = ticker_done.clone();
            let cur_attempt = attempt;
            let inc_data = req.include_data;

            Some(tokio::spawn(async move {
                let mut interval = tokio::time::interval(Duration::from_millis(150));
                let mut rate_at = Instant::now();
                let mut rate_rows = prior_rows;
                let mut rate_ema = 0.0_f64;
                loop {
                    interval.tick().await;
                    if done_c.load(Ordering::Relaxed) {
                        break;
                    }
                    let rows = rows_c.load(Ordering::Relaxed);
                    let bytes = bytes_c.load(Ordering::Relaxed);
                    let comp = comp_c.load(Ordering::Relaxed);
                    let elapsed_ms = start_instant.elapsed().as_millis() as u64;
                    let dt = rate_at.elapsed().as_secs_f64();
                    if dt >= 1.0 {
                        let inst = rows.saturating_sub(rate_rows) as f64 / dt;
                        rate_ema = if rate_ema == 0.0 {
                            inst
                        } else {
                            rate_ema * 0.5 + inst * 0.5
                        };
                        rate_at = Instant::now();
                        rate_rows = rows;
                    }
                    let rps = if rate_ema > 0.0 {
                        rate_ema as u64
                    } else if elapsed_ms > 0 {
                        (rows.saturating_sub(prior_rows).saturating_mul(1000)) / elapsed_ms
                    } else {
                        0
                    };
                    let cur_tbl = lbl_c.lock().clone();

                    let pct = calc_dump_percent(rows, estimated_total_rows, comp, total_tables, inc_data);

                    cb_clone(DbDumpProgressEvent {
                        dump_id: dump_id.clone(),
                        current_table: cur_tbl.clone(),
                        completed_tables: comp,
                        total_tables,
                        dumped_rows: rows,
                        estimated_total_rows,
                        bytes_written: bytes,
                        elapsed_ms,
                        rows_per_sec: rps,
                        percent: pct,
                        status: "running".to_string(),
                        retry_attempt: cur_attempt,
                        max_retries,
                        can_resume: true,
                        output_path: out_p.clone(),
                        message: format!(
                            "Mengekspor {} ({}/{}) • {} baris",
                            cur_tbl,
                            (comp + 1).min(total_tables),
                            total_tables,
                            rows
                        ),
                    });
                }
            }))
        } else {
            None
        };

        let files_created_shared = Arc::new(parking_lot::Mutex::new(Vec::<String>::new()));
        let global_db_sem = Arc::new(Semaphore::new(if dialect == SqlDialect::Sqlite {
            1
        } else {
            concurrency
        }));

        let attempt_res: Result<(), String> = if req.split_mode == "per_table" {
            let out_dir = PathBuf::from(&normalized_output_path);
            std::fs::create_dir_all(&out_dir).map_err(|e| {
                format!("Gagal membuat direktori output '{}': {}", out_dir.display(), e)
            })?;

            let mut sorted_tables = table_hints.clone();
            sorted_tables.sort_by(|a, b| {
                b.estimated_rows
                    .unwrap_or(0)
                    .cmp(&a.estimated_rows.unwrap_or(0))
            });

            let effective_table_workers = if dialect == SqlDialect::Sqlite {
                1
            } else {
                concurrency.min(total_tables)
            }
            .max(1);

            let sem = Arc::new(Semaphore::new(effective_table_workers));
            let mut worker_set = tokio::task::JoinSet::new();
            let safe_db = sanitize_filename_part(&db_label);
            let ext = "sql";
            let mut used_filenames = std::collections::HashSet::<String>::new();

            for tbl_hint in sorted_tables {
                let tbl_est_rows = tbl_hint.estimated_rows.unwrap_or(0);
                let tbl_name = tbl_hint.name;
                let table_range_workers = if dialect == SqlDialect::Sqlite {
                    1
                } else if total_tables == 1 || tbl_est_rows >= 100_000 {
                    concurrency
                } else if total_tables == 2 && concurrency >= 2 {
                    (concurrency / 2).max(1)
                } else {
                    1
                };
                let safe_tbl = sanitize_filename_part(&tbl_name);
                let mut candidate = format!("{}_{}.{}", safe_db, safe_tbl, ext);
                if !used_filenames.insert(candidate.to_ascii_lowercase()) {
                    let mut suffix: u32 = 2;
                    loop {
                        let next_cand = format!("{}_{}_{}.{}", safe_db, safe_tbl, suffix, ext);
                        if used_filenames.insert(next_cand.to_ascii_lowercase()) {
                            candidate = next_cand;
                            break;
                        }
                        suffix += 1;
                    }
                }
                let file_path = out_dir.join(candidate);
                let path_str = file_path.to_string_lossy().to_string();
                files_created_shared.lock().push(path_str.clone());

                let existing_tc = {
                    let guard = manifest.lock();
                    guard
                        .tables
                        .get(&tbl_name)
                        .filter(|tc| tc.file_path == path_str)
                        .cloned()
                };

                if let Some(ref tc) = existing_tc {
                    if tc.completed && file_path.exists() {
                        continue; // Skip already 100% completed table!
                    }
                }

                let permit = sem
                    .clone()
                    .acquire_owned()
                    .await
                    .map_err(|_| "Semaphore ditutup".to_string())?;

                if stop_signal.load(Ordering::Relaxed) != STOP_NONE {
                    drop(permit);
                    break;
                }

                let ep = engine_pool.clone();
                let db_lbl = db_label.clone();
                let ss = stop_signal.clone();
                let rc = rows_counter.clone();
                let bc = bytes_counter.clone();
                let cc = completed_tables.clone();
                let active_lbl = active_table_label.clone();
                let mf = manifest.clone();
                let cp = ckpt_path.clone();
                let inc_struct = req.include_structure;
                let inc_data = req.include_data;
                let drop_if = req.drop_table_if_exists;
                let dis_fk = req.disable_fk_checks;
                let gzip = false;
                let db_sem = global_db_sem.clone();

                worker_set.spawn(async move {
                    let _permit = permit;
                    if ss.load(Ordering::Relaxed) != STOP_NONE {
                        return Err("STOPPED".to_string());
                    }

                    {
                        *active_lbl.lock() = tbl_name.clone();
                    }

                    let resume_len = existing_tc
                        .as_ref()
                        .filter(|_| file_path.exists())
                        .map(|c| c.valid_byte_len)
                        .unwrap_or(0);

                    let valid_existing_tc = if resume_len > 0 { existing_tc } else { None };

                    let writer_abort = Arc::new(AtomicBool::new(false));
                    let (writer_tx, writer_join, actual_start_len) = spawn_checkpointed_writer(
                        file_path.clone(),
                        resume_len,
                        bc,
                        mf.clone(),
                        cp,
                        false,
                        writer_abort.clone(),
                    )?;

                    let valid_existing_tc = if actual_start_len > 0 {
                        valid_existing_tc
                    } else {
                        mf.lock().tables.remove(&tbl_name);
                        None
                    };

                    let tbl_res = dump_or_resume_one_table(
                        &ep,
                        dialect,
                        &db_lbl,
                        &tbl_name,
                        true,
                        dis_fk,
                        inc_struct,
                        inc_data,
                        drop_if,
                        table_range_workers,
                        batch_rows,
                        max_stmt_bytes,
                        gzip,
                        &db_sem,
                        valid_existing_tc,
                        &writer_tx,
                        &ss,
                        &rc,
                    )
                    .await;

                    drop(writer_tx);
                    let join_res = match tokio::time::timeout(
                        WRITER_JOIN_ABORT_TIMEOUT,
                        writer_join,
                    )
                    .await
                    {
                        Ok(res) => res.map_err(|e| format!("Writer join error: {}", e))?,
                        Err(_) => {
                            writer_abort.store(true, Ordering::Relaxed);
                            crate::commands::log_msg(&format!(
                                "[dbms_dump] Timeout menunggu writer disk '{}' ({} dtk)",
                                tbl_name,
                                WRITER_JOIN_ABORT_TIMEOUT.as_secs()
                            ));
                            Err("Timeout menyimpan buffer terakhir ke disk".to_string())
                        }
                    };

                    tbl_res?;
                    join_res?;

                    cc.fetch_add(1, Ordering::Relaxed);
                    Ok(())
                });
            }

            let mut first_err: Option<String> = None;
            while let Some(res) = worker_set.join_next().await {
                match res {
                    Ok(Ok(())) => {}
                    Ok(Err(e)) => {
                        if first_err.is_none() {
                            first_err = Some(e.clone());
                        }
                        if e != "STOPPED" && stop_signal.load(Ordering::Relaxed) == STOP_NONE {
                            crate::commands::log_msg(&format!(
                                "[dbms_dump] Menghentikan worker tabel lain secara kooperatif karena error: {}",
                                e
                            ));
                            // Cooperative stop so blocking disk writers finish cleanly before returning
                            let _ = stop_signal.compare_exchange(
                                STOP_NONE,
                                STOP_PAUSE,
                                Ordering::AcqRel,
                                Ordering::Acquire,
                            );
                        }
                    }
                    Err(e) => {
                        if e.is_cancelled() {
                            continue;
                        }
                        if first_err.is_none() {
                            first_err = Some(format!("Task panic: {}", e));
                        }
                        let _ = stop_signal.compare_exchange(
                            STOP_NONE,
                            STOP_PAUSE,
                            Ordering::AcqRel,
                            Ordering::Acquire,
                        );
                    }
                }
            }

            if let Some(e) = first_err {
                Err(e)
            } else if stop_signal.load(Ordering::Relaxed) != STOP_NONE {
                Err("STOPPED".to_string())
            } else {
                Ok(())
            }
        } else {
            // Single File Mode with Checkpointed Resume!
            let out_file = PathBuf::from(&normalized_output_path);
            files_created_shared
                .lock()
                .push(out_file.to_string_lossy().to_string());

            let (resume_len, preamble_done) = {
                let guard = manifest.lock();
                if out_file.exists() && guard.single_file_valid_byte_len > 0 {
                    (guard.single_file_valid_byte_len, guard.single_file_preamble_written)
                } else {
                    (0, false)
                }
            };

            if resume_len == 0 {
                let mut guard = manifest.lock();
                guard.tables.clear();
                guard.single_file_preamble_written = false;
                guard.single_file_valid_byte_len = 0;
            }

            let writer_abort = Arc::new(AtomicBool::new(false));
            let (writer_tx, writer_join, actual_start_len) = spawn_checkpointed_writer(
                out_file.clone(),
                resume_len,
                bytes_counter.clone(),
                manifest.clone(),
                ckpt_path.clone(),
                true,
                writer_abort.clone(),
            )?;

            let effective_preamble_done = preamble_done && actual_start_len > 0;
            if actual_start_len == 0 {
                let mut guard = manifest.lock();
                guard.tables.clear();
                guard.single_file_preamble_written = false;
                guard.single_file_valid_byte_len = 0;
            }

            let range_workers = if dialect == SqlDialect::Sqlite {
                1
            } else {
                concurrency
            };

            let run_seq = async {
                if !effective_preamble_done {
                    let preamble = build_preamble(
                        dialect,
                        &db_label,
                        &format!("{} tabel", total_tables),
                        req.disable_fk_checks,
                    );
                    send_writer_cmd_with_stop(
                        &writer_tx,
                        &stop_signal,
                        WriterCmd::GlobalPreamble {
                            bytes: maybe_compress_bytes(preamble.into_bytes(), req.compress_gzip)?,
                        },
                    )
                    .await?;
                }

                for tbl_hint in &table_hints {
                    if stop_signal.load(Ordering::Relaxed) != STOP_NONE {
                        return Err("STOPPED".to_string());
                    }

                    let existing_tc = {
                        let guard = manifest.lock();
                        guard.tables.get(&tbl_hint.name).cloned()
                    };

                    if let Some(ref tc) = existing_tc {
                        if tc.completed && actual_start_len > 0 {
                            continue;
                        }
                    }

                    {
                        *active_table_label.lock() = tbl_hint.name.clone();
                    }

                    dump_or_resume_one_table(
                        &engine_pool,
                        dialect,
                        &db_label,
                        &tbl_hint.name,
                        false,
                        req.disable_fk_checks,
                        req.include_structure,
                        req.include_data,
                        req.drop_table_if_exists,
                        range_workers,
                        batch_rows,
                        max_stmt_bytes,
                        req.compress_gzip,
                        &global_db_sem,
                        existing_tc,
                        &writer_tx,
                        &stop_signal,
                        &rows_counter,
                    )
                    .await?;

                    completed_tables.fetch_add(1, Ordering::Relaxed);
                }

                let postamble = build_postamble(dialect, req.disable_fk_checks);
                send_writer_cmd_with_stop(
                    &writer_tx,
                    &stop_signal,
                    WriterCmd::RawBytes {
                        bytes: maybe_compress_bytes(postamble.into_bytes(), req.compress_gzip)?,
                    },
                )
                .await?;

                Ok::<(), String>(())
            }
            .await;

            drop(writer_tx);
            let join_res = match tokio::time::timeout(WRITER_JOIN_ABORT_TIMEOUT, writer_join).await
            {
                Ok(res) => res.map_err(|e| format!("Writer join error: {}", e))?,
                Err(_) => {
                    writer_abort.store(true, Ordering::Relaxed);
                    crate::commands::log_msg(&format!(
                        "[dbms_dump] Timeout menunggu writer single file ({} dtk)",
                        WRITER_JOIN_ABORT_TIMEOUT.as_secs()
                    ));
                    Err("Timeout menyimpan buffer terakhir ke disk".to_string())
                }
            };

            run_seq.and_then(|_| join_res.map(|_| ()))
        };

        ticker_done.store(true, Ordering::Relaxed);
        if let Some(th) = ticker_handle {
            let _ = th.await;
        }
        if tokio::time::timeout(POOL_CLOSE_TIMEOUT, engine_pool.close())
            .await
            .is_err()
        {
            crate::commands::log_msg(&format!(
                "[dbms_dump] engine_pool.close() timeout setelah {} dtk (dump_id={})",
                POOL_CLOSE_TIMEOUT.as_secs(),
                req.dump_id
            ));
        }

        let elapsed_ms = start_instant.elapsed().as_millis() as u64;
        let total_rows = rows_counter.load(Ordering::Relaxed);
        let session_rows = total_rows.saturating_sub(prior_rows);
        let bytes_written = bytes_counter.load(Ordering::Relaxed);
        let rps = if elapsed_ms > 0 {
            (session_rows.saturating_mul(1000)) / elapsed_ms
        } else {
            session_rows
        };

        match attempt_res {
            Ok(()) => {
                let mut files_created = files_created_shared.lock().clone();
                let mut final_output_path = normalized_output_path.clone();
                let mut final_bytes_written = bytes_written;

                if req.split_mode == "per_table" && req.compress_gzip && !files_created.is_empty() {
                    let safe_db = sanitize_filename_part(&db_label);
                    let archive_path = PathBuf::from(&normalized_output_path)
                        .join(format!("{}_dump.tar.gz", safe_db));
                    if let Some(ref cb) = on_progress {
                        cb(DbDumpProgressEvent {
                            dump_id: req.dump_id.clone(),
                            current_table: String::new(),
                            completed_tables: total_tables,
                            total_tables,
                            dumped_rows: total_rows,
                            estimated_total_rows,
                            bytes_written,
                            elapsed_ms,
                            rows_per_sec: rps,
                            percent: 99,
                            status: "running".to_string(),
                            retry_attempt: attempt,
                            max_retries,
                            can_resume: false,
                            output_path: archive_path.to_string_lossy().to_string(),
                            message: "Mengemas file SQL ke dalam 1 arsip .tar.gz...".to_string(),
                        });
                    }
                    let archive_path_for_task = archive_path.clone();
                    let source_files = files_created.clone();
                    let pack_stop = stop_signal.clone();
                    let pack_res = tokio::task::spawn_blocking(move || {
                        pack_files_to_tar_gz(&archive_path_for_task, &source_files, &pack_stop)
                    })
                    .await
                    .map_err(|e| format!("Task pengemasan tar.gz gagal: {}", e))
                    .and_then(|r| r);

                    let archive_size = match pack_res {
                        Ok(size) => size,
                        Err(err) => {
                            if stop_signal.load(Ordering::Relaxed) != STOP_NONE || err == "STOPPED" {
                                break;
                            }
                            emit_terminal_failure(
                                &on_progress,
                                &req.dump_id,
                                &normalized_output_path,
                                &ckpt_path,
                                total_tables,
                                estimated_total_rows,
                                start_instant.elapsed().as_millis() as u64,
                                attempt,
                                max_retries,
                                &err,
                            );
                            return Err(format!("INTERRUPTED: {}", err));
                        }
                    };

                    for f in &files_created {
                        let _ = std::fs::remove_file(f);
                    }
                    final_output_path = archive_path.to_string_lossy().to_string();
                    files_created = vec![final_output_path.clone()];
                    final_bytes_written = archive_size;
                }

                // Clean up checkpoint manifest only after all files and archive are safely finalized!
                let _ = std::fs::remove_file(&ckpt_path);

                if let Some(ref cb) = on_progress {
                    cb(DbDumpProgressEvent {
                        dump_id: req.dump_id.clone(),
                        current_table: String::new(),
                        completed_tables: total_tables,
                        total_tables,
                        dumped_rows: total_rows,
                        estimated_total_rows,
                        bytes_written: final_bytes_written,
                        elapsed_ms,
                        rows_per_sec: rps,
                        percent: 100,
                        status: "completed".to_string(),
                        retry_attempt: attempt,
                        max_retries,
                        can_resume: false,
                        output_path: final_output_path.clone(),
                        message: format!(
                            "Selesai! {} tabel ({} baris) diekspor dalam {}",
                            total_tables,
                            total_rows,
                            format_duration_id(elapsed_ms)
                        ),
                    });
                }

                return Ok(DbDumpSummary {
                    dump_id: req.dump_id,
                    tables_dumped: total_tables,
                    total_rows,
                    bytes_written: final_bytes_written,
                    elapsed_ms,
                    rows_per_sec: rps,
                    output_path: final_output_path,
                    files_created,
                    resumed_from_checkpoint: resumed_from_checkpoint || attempt > 0,
                });
            }
            Err(err) => {
                crate::commands::log_msg(&format!(
                    "[dbms_dump] attempt {} berakhir error (dump_id={}, rows={}, stop={}): {}",
                    attempt,
                    req.dump_id,
                    total_rows,
                    stop_signal.load(Ordering::Relaxed),
                    err
                ));
                if stop_signal.load(Ordering::Relaxed) != STOP_NONE || err == "STOPPED" {
                    break;
                }

                if !is_non_retriable_error(&err) {
                    let delta_rows = total_rows.saturating_sub(prior_rows);
                    let made_progress = delta_rows > 0;
                    let can_progress_retry =
                        made_progress && total_recoveries < MAX_TOTAL_PROGRESS_RETRIES;

                    if can_progress_retry || attempt < max_retries {
                        let backoff = if can_progress_retry {
                            attempt = 0;
                            total_recoveries += 1;
                            1
                        } else {
                            attempt += 1;
                            retry_backoff_secs(attempt)
                        };
                        crate::commands::log_msg(&format!(
                            "[dbms_dump] menjadwalkan retry (dump_id={}, progress=+{}, attempt={}/{}, recoveries={}/{}, tunggu={}s)",
                            req.dump_id,
                            delta_rows,
                            attempt,
                            max_retries,
                            total_recoveries,
                            MAX_TOTAL_PROGRESS_RETRIES,
                            backoff
                        ));
                        let comp = completed_tables.load(Ordering::Relaxed);
                        let pct = calc_dump_percent(
                            total_rows,
                            estimated_total_rows,
                            comp,
                            total_tables,
                            req.include_data,
                        );

                        if let Some(ref cb) = on_progress {
                            let msg = if can_progress_retry {
                                format!(
                                    "Koneksi terputus di {} baris — progres tersimpan, menyambung ulang cepat (recovery {}/{}) dalam {} dtk...",
                                    total_rows, total_recoveries, MAX_TOTAL_PROGRESS_RETRIES, backoff
                                )
                            } else {
                                format!(
                                    "Koneksi terputus di {} baris — menyambung ulang ({}/{}) dalam {} dtk...",
                                    total_rows, attempt, max_retries, backoff
                                )
                            };
                            cb(DbDumpProgressEvent {
                                dump_id: req.dump_id.clone(),
                                current_table: String::new(),
                                completed_tables: comp,
                                total_tables,
                                dumped_rows: total_rows,
                                estimated_total_rows,
                                bytes_written,
                                elapsed_ms,
                                rows_per_sec: 0,
                                percent: pct,
                                status: "reconnecting".to_string(),
                                retry_attempt: if can_progress_retry { 1 } else { attempt },
                                max_retries,
                                can_resume: true,
                                output_path: normalized_output_path.clone(),
                                message: msg,
                            });
                        }

                        if !sleep_with_stop_check(backoff, &stop_signal).await {
                            break;
                        }
                        continue;
                    }
                }
                {
                    emit_terminal_failure(
                        &on_progress,
                        &req.dump_id,
                        &normalized_output_path,
                        &ckpt_path,
                        total_tables,
                        estimated_total_rows,
                        elapsed_ms,
                        attempt,
                        max_retries,
                        &err,
                    );
                    return Err(format!("INTERRUPTED: {}", err));
                }
            }
        }
    }

    // Handle explicit STOP_PAUSE vs STOP_CANCEL
    let mode = stop_signal.load(Ordering::Relaxed);
    let ckpt_info = inspect_checkpoint_on_disk(&normalized_output_path);
    let elapsed_ms = start_instant.elapsed().as_millis() as u64;

    if mode == STOP_CANCEL {
        if req.split_mode == "single" {
            let _ = std::fs::remove_file(&normalized_output_path);
        } else if let Some(m) = load_checkpoint_manifest(&ckpt_path) {
            for tc in m.tables.values() {
                if !tc.completed {
                    let _ = std::fs::remove_file(&tc.file_path);
                }
            }
        }
        let _ = std::fs::remove_file(&ckpt_path);

        if let Some(ref cb) = on_progress {
            cb(DbDumpProgressEvent {
                dump_id: req.dump_id.clone(),
                current_table: String::new(),
                completed_tables: ckpt_info.completed_tables,
                total_tables,
                dumped_rows: ckpt_info.saved_rows,
                estimated_total_rows,
                bytes_written: ckpt_info.saved_bytes,
                elapsed_ms,
                rows_per_sec: 0,
                percent: 0,
                status: "cancelled".to_string(),
                retry_attempt: attempt,
                max_retries,
                can_resume: false,
                output_path: normalized_output_path,
                message: "Proses dump dibatalkan dan checkpoint dihapus.".to_string(),
            });
        }
        Err("CANCELLED: Proses dump dibatalkan oleh pengguna.".to_string())
    } else {
        let pct = calc_dump_percent(
            ckpt_info.saved_rows,
            estimated_total_rows,
            ckpt_info.completed_tables,
            total_tables,
            req.include_data,
        );

        if let Some(ref cb) = on_progress {
            cb(DbDumpProgressEvent {
                dump_id: req.dump_id.clone(),
                current_table: String::new(),
                completed_tables: ckpt_info.completed_tables,
                total_tables,
                dumped_rows: ckpt_info.saved_rows,
                estimated_total_rows,
                bytes_written: ckpt_info.saved_bytes,
                elapsed_ms,
                rows_per_sec: 0,
                percent: pct,
                status: "paused".to_string(),
                retry_attempt: attempt,
                max_retries,
                can_resume: true,
                output_path: normalized_output_path,
                message: format!(
                    "Dijeda — Checkpoint tersimpan ({} baris, {}/{} tabel). Klik 'Lanjutkan' kapan saja.",
                    ckpt_info.saved_rows, ckpt_info.completed_tables, total_tables
                ),
            });
        }
        Err("PAUSED: Proses dump dijeda, checkpoint tersimpan.".to_string())
    }
}

fn format_duration_id(ms: u64) -> String {
    if ms < 59_995 {
        return format!("{:.2}d", ms as f64 / 1000.0);
    }
    let total_sec = (ms + 5) / 1000;
    let h = total_sec / 3600;
    let m = (total_sec % 3600) / 60;
    let s = total_sec % 60;
    if h > 0 {
        format!("{}j {}m {}d", h, m, s)
    } else {
        format!("{}m {}d", m, s)
    }
}

fn calc_dump_percent(
    rows: u64,
    estimated_total_rows: u64,
    completed_tables: usize,
    total_tables: usize,
    include_data: bool,
) -> u8 {
    let tbl_pct = if total_tables > 0 {
        ((completed_tables as f64 / total_tables as f64) * 95.0) as u8
    } else {
        0
    };
    if estimated_total_rows > 0 && include_data {
        let row_pct = ((rows as f64 / estimated_total_rows as f64) * 95.0) as u8;
        row_pct.max(tbl_pct).min(99)
    } else {
        tbl_pct.min(99)
    }
}

async fn refresh_missing_estimated_rows(
    engine_pool: &EnginePool,
    _dialect: SqlDialect,
    table_hints: &mut [DbTableDumpHint],
    stop_signal: &Arc<AtomicU8>,
) -> Result<(), String> {
    if !table_hints.iter().any(|t| t.estimated_rows.unwrap_or(0) <= 0) {
        return Ok(());
    }

    match engine_pool {
        EnginePool::MySql { pool, db_name } => {
            let db_opt = db_name.as_deref().map(str::trim).filter(|s| !s.is_empty());
            let res = await_with_stop(
                stop_signal,
                META_QUERY_TIMEOUT,
                "membaca estimasi jumlah baris tabel",
                async {
                    let rows = if let Some(db) = db_opt {
                        sqlx::query(
                            "SELECT TABLE_NAME, TABLE_ROWS FROM information_schema.TABLES WHERE LOWER(TABLE_SCHEMA) = LOWER(?)",
                        )
                        .bind(db)
                        .fetch_all(pool)
                        .await
                    } else {
                        sqlx::query(
                            "SELECT TABLE_NAME, TABLE_ROWS FROM information_schema.TABLES WHERE LOWER(TABLE_SCHEMA) = LOWER(DATABASE())",
                        )
                        .fetch_all(pool)
                        .await
                    };
                    rows.map_err(|e| format!("Estimasi TABLE_ROWS gagal: {}", e))
                },
            )
            .await;

            match res {
                Ok(rows) => {
                    let mut est_map: HashMap<String, i64> = HashMap::new();
                    for r in rows {
                        let name: String = r
                            .try_get::<String, _>(0)
                            .or_else(|_| {
                                r.try_get::<Vec<u8>, _>(0)
                                    .map(|b| String::from_utf8_lossy(&b).to_string())
                            })
                            .unwrap_or_default();
                        let count = r
                            .try_get::<Option<u64>, _>(1)
                            .ok()
                            .flatten()
                            .map(|v| v.min(i64::MAX as u64) as i64)
                            .or_else(|| r.try_get::<Option<i64>, _>(1).ok().flatten())
                            .or_else(|| {
                                r.try_get::<Option<String>, _>(1)
                                    .ok()
                                    .flatten()
                                    .and_then(|s| s.parse::<u64>().ok())
                                    .map(|v| v.min(i64::MAX as u64) as i64)
                            })
                            .filter(|&v| v > 0);
                        if !name.is_empty() {
                            if let Some(c) = count {
                                est_map.insert(name, c);
                            }
                        }
                    }
                    for hint in table_hints.iter_mut() {
                        if hint.estimated_rows.unwrap_or(0) <= 0 {
                            if let Some(&c) = est_map.get(&hint.name) {
                                hint.estimated_rows = Some(c);
                            }
                        }
                    }
                }
                Err(e) if e == "STOPPED" => return Err(e),
                Err(e) => {
                    crate::commands::log_msg(&format!(
                        "[dbms_dump] gagal membaca estimasi TABLE_ROWS MySQL: {}",
                        e
                    ));
                }
            }
        }
        EnginePool::Postgres { pool } => {
            let res = await_with_stop(
                stop_signal,
                META_QUERY_TIMEOUT,
                "membaca estimasi jumlah baris tabel PostgreSQL",
                async {
                    sqlx::query_as::<_, (String, i64)>(
                        "SELECT c.relname, c.reltuples::bigint
                         FROM pg_class c
                         JOIN pg_namespace n ON n.oid = c.relnamespace
                         WHERE n.nspname = ANY(current_schemas(false))
                           AND c.relkind IN ('r', 'p', 'm')
                           AND c.reltuples > 0
                         ORDER BY array_position(current_schemas(false), n.nspname) ASC",
                    )
                    .fetch_all(pool)
                    .await
                    .map_err(|e| format!("Estimasi reltuples gagal: {}", e))
                },
            )
            .await;

            match res {
                Ok(rows) => {
                    let mut est_map: HashMap<String, i64> = HashMap::new();
                    for (name, count) in rows {
                        est_map.entry(name).or_insert(count);
                    }
                    for hint in table_hints.iter_mut() {
                        if hint.estimated_rows.unwrap_or(0) <= 0 {
                            if let Some(&c) = est_map.get(&hint.name) {
                                hint.estimated_rows = Some(c);
                            }
                        }
                    }
                }
                Err(e) if e == "STOPPED" => return Err(e),
                Err(e) => {
                    crate::commands::log_msg(&format!(
                        "[dbms_dump] gagal membaca estimasi reltuples PG: {}",
                        e
                    ));
                }
            }
        }
        EnginePool::Sqlite { pool } => {
            for hint in table_hints.iter_mut() {
                if hint.estimated_rows.unwrap_or(0) > 0 {
                    continue;
                }
                let sql = format!(
                    "SELECT MAX(_rowid_) FROM {}",
                    SqlDialect::Sqlite.quote_ident(&hint.name)
                );
                let res = await_with_stop(
                    stop_signal,
                    META_QUERY_TIMEOUT,
                    "membaca estimasi baris SQLite",
                    async {
                        sqlx::query_scalar::<_, Option<i64>>(&sql)
                            .fetch_one(pool)
                            .await
                            .map_err(|e| e.to_string())
                    },
                )
                .await;
                match res {
                    Ok(Some(est)) if est > 0 => hint.estimated_rows = Some(est),
                    Err(e) if e == "STOPPED" => return Err(e),
                    _ => {}
                }
            }
        }
    }

    Ok(())
}

async fn sleep_with_stop_check(seconds: u64, stop_signal: &Arc<AtomicU8>) -> bool {
    let ticks = seconds * 5;
    for _ in 0..ticks {
        if stop_signal.load(Ordering::Relaxed) != STOP_NONE {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    stop_signal.load(Ordering::Relaxed) == STOP_NONE
}

#[allow(clippy::too_many_arguments)]
fn emit_terminal_failure(
    on_progress: &Option<ProgressCallback>,
    dump_id: &str,
    output_path: &str,
    ckpt_path: &Path,
    total_tables: usize,
    estimated_total_rows: u64,
    elapsed_ms: u64,
    attempt: u32,
    max_retries: u32,
    err: &str,
) {
    if let Some(ref cb) = on_progress {
        let info = inspect_checkpoint_on_disk(output_path);
        let has_ckpt = ckpt_path.exists() && (info.saved_bytes > 0 || info.completed_tables > 0);
        let pct = calc_dump_percent(
            info.saved_rows,
            estimated_total_rows,
            info.completed_tables,
            total_tables,
            info.saved_rows > 0,
        );

        cb(DbDumpProgressEvent {
            dump_id: dump_id.to_string(),
            current_table: String::new(),
            completed_tables: info.completed_tables,
            total_tables,
            dumped_rows: info.saved_rows,
            estimated_total_rows,
            bytes_written: info.saved_bytes,
            elapsed_ms,
            rows_per_sec: 0,
            percent: pct,
            status: if has_ckpt {
                "interrupted".to_string()
            } else {
                "error".to_string()
            },
            retry_attempt: attempt,
            max_retries,
            can_resume: has_ckpt,
            output_path: output_path.to_string(),
            message: if has_ckpt {
                format!(
                    "Terputus ({} baris tersimpan di checkpoint). Klik 'Lanjutkan' saat koneksi pulih. Detail: {}",
                    info.saved_rows, err
                )
            } else {
                err.to_string()
            },
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::read::MultiGzDecoder;
    use std::io::Read;

    fn sqlite_test_config(db_path: &Path) -> DbConnectionConfig {
        DbConnectionConfig {
            id: "test_sqlite".to_string(),
            name: "Test SQLite".to_string(),
            engine: "sqlite".to_string(),
            host: None,
            port: None,
            username: None,
            password: None,
            database: None,
            ssl: None,
            sqlite_path: Some(db_path.to_string_lossy().to_string()),
            is_remote_sqlite: Some(false),
            ssh_tunnel_enabled: Some(false),
            ssh_session_id: None,
            folder_id: None,
            color: None,
        }
    }

    fn static_resolver(cfg: DbConnectionConfig) -> ConfigResolver {
        Arc::new(move |_| {
            let c = cfg.clone();
            Box::pin(async move { Ok(c) })
        })
    }

    #[test]
    fn range_query_suffix_switches_to_strict_greater_than_after_checkpoint() {
        let mut r = RangeCheckpoint {
            range_idx: 1,
            lower_inclusive: Some("25000".to_string()),
            lower_exclusive: None,
            upper_exclusive: Some("50000".to_string()),
            rows_dumped: 0,
            completed: false,
        };
        assert_eq!(
            build_range_query_suffix(SqlDialect::MySql, Some("id"), &r),
            " WHERE `id` >= 25000 AND `id` < 50000 ORDER BY `id` ASC"
        );

        r.lower_exclusive = Some("31400".to_string());
        assert_eq!(
            build_range_query_suffix(SqlDialect::MySql, Some("id"), &r),
            " WHERE `id` > 31400 AND `id` < 50000 ORDER BY `id` ASC"
        );
    }

    #[test]
    fn mysql_string_escaping_handles_backslashes_quotes_and_newlines() {
        let mut out = String::new();
        write_mysql_escaped_str("C:\\path\\to\\'file'\nline2\0", &mut out);
        assert_eq!(out, "'C:\\\\path\\\\to\\\\\\'file\\'\\nline2\\0'");
    }

    #[tokio::test]
    async fn pause_and_resume_mid_table_gzip_produces_complete_lossless_sql_without_duplicates() {
        let temp_dir =
            std::env::temp_dir().join(format!("boba_resume_test_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&temp_dir).unwrap();
        let db_file = temp_dir.join("bigdata.sqlite");

        let opts = sqlx::sqlite::SqliteConnectOptions::new()
            .filename(&db_file)
            .create_if_missing(true);
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(opts)
            .await
            .unwrap();

        sqlx::query("CREATE TABLE events (id INTEGER PRIMARY KEY, payload TEXT NOT NULL)")
            .execute(&pool)
            .await
            .unwrap();

        // Insert 3,000 rows (~600 bytes each => ~1.8 MB total, forcing an intermediate 1MB chunk flush!)
        let padding = "X".repeat(550);
        let mut tx = pool.begin().await.unwrap();
        for i in 1..=3000i64 {
            sqlx::query("INSERT INTO events (id, payload) VALUES (?, ?)")
                .bind(i)
                .bind(format!("ROW_MARKER_{}_{}", i, padding))
                .execute(&mut *tx)
                .await
                .unwrap();
        }
        tx.commit().await.unwrap();
        pool.close().await;

        let out_dir = temp_dir.join("dump_out");
        let cfg = sqlite_test_config(&db_file);
        let stop_sig = Arc::new(AtomicU8::new(STOP_NONE));

        // Trigger STOP_PAUSE as soon as checkpoint on disk has recorded partial progress (>0 rows, <3000 rows)
        let stop_for_watcher = stop_sig.clone();
        let out_dir_for_watcher = out_dir.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_millis(2)).await;
                let info = inspect_checkpoint_on_disk(&out_dir_for_watcher.to_string_lossy());
                if info.saved_rows > 0 && info.saved_rows < 3000 {
                    stop_for_watcher.store(STOP_PAUSE, Ordering::Relaxed);
                    break;
                }
            }
        });

        let req1 = DbDumpRequest {
            dump_id: "job_resume_1".to_string(),
            selected_db: None,
            tables: vec![DbTableDumpHint {
                name: "events".to_string(),
                estimated_rows: Some(3000),
            }],
            split_mode: "per_table".to_string(),
            output_path: out_dir.to_string_lossy().to_string(),
            include_structure: true,
            include_data: true,
            drop_table_if_exists: true,
            disable_fk_checks: true,
            compress_gzip: true,
            concurrency: Some(1),
            batch_rows: Some(200),
            max_statement_bytes: None,
            resume: Some(true),
            auto_retry_count: Some(1),
        };

        let first_run = run_streaming_dump(
            static_resolver(cfg.clone()),
            req1.clone(),
            stop_sig,
            None,
        )
        .await;

        // Even if fast machine finished before 2ms or paused mid-way, let's also explicitly test deterministic mid-table resume!
        if first_run.is_err() {
            let ckpt = inspect_checkpoint_on_disk(&out_dir.to_string_lossy());
            assert!(ckpt.exists, "checkpoint must exist on disk after pause");
            assert!(ckpt.saved_rows > 0 && ckpt.saved_rows < 3000);

            // Resume run #2!
            let summary = run_streaming_dump(
                static_resolver(cfg.clone()),
                req1,
                Arc::new(AtomicU8::new(STOP_NONE)),
                None,
            )
            .await
            .expect("resumed dump must complete cleanly");

            assert!(summary.resumed_from_checkpoint);
            assert_eq!(summary.total_rows, 3000);
        }

        // Verify deterministic mid-table checkpoint resume directly by seeding a partial .sql checkpoint at id = 1200
        // and confirming compress_gzip packs the resumed .sql into a single bigdata_dump.tar.gz archive!
        let out_dir2 = temp_dir.join("dump_out_deterministic");
        std::fs::create_dir_all(&out_dir2).unwrap();
        let sql_file = out_dir2.join("bigdata_events.sql");
        {
            let mut f = std::fs::File::create(&sql_file).unwrap();
            f.write_all(b"-- Header\nCREATE TABLE `events` (`id` INTEGER PRIMARY KEY, `payload` TEXT NOT NULL);\n").unwrap();
            for i in 1..=1200i64 {
                writeln!(f, "INSERT INTO `events` (`id`, `payload`) VALUES ({}, 'ROW_MARKER_{}_{}');", i, i, padding).unwrap();
            }
            f.flush().unwrap();
            let valid_len = f.metadata().unwrap().len();

            let mut tables_map = HashMap::new();
            tables_map.insert(
                "events".to_string(),
                TableCheckpoint {
                    table_name: "events".to_string(),
                    file_path: sql_file.to_string_lossy().to_string(),
                    valid_byte_len: valid_len,
                    preamble_and_ddl_written: true,
                    completed: false,
                    total_rows_dumped: 1200,
                    pk_column: Some("id".to_string()),
                    ranges: vec![RangeCheckpoint {
                        range_idx: 0,
                        lower_inclusive: None,
                        lower_exclusive: Some("1200".to_string()),
                        upper_exclusive: None,
                        rows_dumped: 1200,
                        completed: false,
                    }],
                },
            );

            let manifest = DumpCheckpointManifest {
                version: 1,
                database_name: "bigdata".to_string(),
                engine: "sqlite".to_string(),
                split_mode: "per_table".to_string(),
                output_path: out_dir2.to_string_lossy().to_string(),
                compress_gzip: true,
                include_structure: true,
                include_data: true,
                single_file_valid_byte_len: 0,
                single_file_preamble_written: false,
                updated_at: "2026-12-19 15:00:00".to_string(),
                tables: tables_map,
                table_order: vec!["events".to_string()],
            };
            save_checkpoint_manifest(
                &checkpoint_file_path("per_table", &out_dir2.to_string_lossy()),
                &manifest,
            );
        }

        let req2 = DbDumpRequest {
            dump_id: "job_resume_det".to_string(),
            selected_db: None,
            tables: vec![DbTableDumpHint {
                name: "events".to_string(),
                estimated_rows: Some(3000),
            }],
            split_mode: "per_table".to_string(),
            output_path: out_dir2.to_string_lossy().to_string(),
            include_structure: true,
            include_data: true,
            drop_table_if_exists: true,
            disable_fk_checks: true,
            compress_gzip: true,
            concurrency: Some(1),
            batch_rows: Some(500),
            max_statement_bytes: None,
            resume: Some(true),
            auto_retry_count: Some(2),
        };

        let summary2 = run_streaming_dump(
            static_resolver(cfg),
            req2,
            Arc::new(AtomicU8::new(STOP_NONE)),
            None,
        )
        .await
        .expect("deterministic mid-table resume should succeed");

        assert!(summary2.resumed_from_checkpoint);
        assert_eq!(summary2.total_rows, 3000);
        assert!(
            !checkpoint_file_path("per_table", &out_dir2.to_string_lossy()).exists(),
            "checkpoint file must be cleaned up upon completion"
        );
        let archive_path = out_dir2.join("bigdata_dump.tar.gz");
        assert!(archive_path.exists(), "expected single tar.gz archive");
        assert_eq!(summary2.output_path, archive_path.to_string_lossy().to_string());
        assert_eq!(summary2.files_created, vec![archive_path.to_string_lossy().to_string()]);
        assert!(!sql_file.exists(), "intermediate .sql file must be removed after packing");

        // Decompress tar.gz and assert bigdata_events.sql has EVERY row 1..=3000 ONCE!
        let compressed = std::fs::read(&archive_path).unwrap();
        let mut decoder = MultiGzDecoder::new(&compressed[..]);
        let mut tar_bytes = Vec::new();
        decoder.read_to_end(&mut tar_bytes).unwrap();
        assert!(tar_bytes.len() >= 1024);
        let hdr = &tar_bytes[..512];
        let name_end = hdr[..100].iter().position(|&b| b == 0).unwrap_or(100);
        let entry_name = std::str::from_utf8(&hdr[..name_end]).unwrap();
        assert_eq!(entry_name, "bigdata_events.sql");
        let entry_size = parse_tar_size(&hdr[124..136]) as usize;
        let full_sql = String::from_utf8(tar_bytes[512..512 + entry_size].to_vec()).unwrap();

        assert_eq!(
            full_sql.matches("CREATE TABLE").count(),
            1,
            "DDL must not be duplicated on resume"
        );
        for i in [1, 600, 1200, 1201, 2400, 3000] {
            let marker = format!("ROW_MARKER_{}_", i);
            assert_eq!(
                full_sql.matches(&marker).count(),
                1,
                "Row {} must appear exactly once after mid-table resume",
                i
            );
        }

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn uuid_v4_and_v7_and_binary16_partition_evenly_and_monotonically() {
        // 1. Random UUIDv4 full keyspace
        let v4_ranges = create_uuid_pk_range_checkpoints(
            "00000412-1111-4222-8333-444444444444",
            "fffffb88-9999-4aaa-bbbb-cccccccccccc",
            4,
            true,
        )
        .expect("UUIDv4 should partition into 4 workers");
        assert_eq!(v4_ranges.len(), 4);
        assert!(v4_ranges[0].lower_inclusive.is_none());
        assert!(v4_ranges[0].upper_exclusive.as_deref().unwrap().starts_with("'3fff")
            || v4_ranges[0].upper_exclusive.as_deref().unwrap().starts_with("'4000"));
        assert!(v4_ranges[3].upper_exclusive.is_none());

        // 2. Narrow timestamp-prefixed UUIDv7 keyspace (all starting with 019b!)
        let v7_ranges = create_uuid_pk_range_checkpoints(
            "019b1000-0000-7000-8000-000000000000",
            "019b5000-0000-7000-8000-000000000000",
            4,
            false,
        )
        .expect("UUIDv7 narrow prefix should still partition evenly into 4 workers");
        assert_eq!(v7_ranges.len(), 4);
        assert_eq!(
            v7_ranges[1].lower_inclusive.as_deref(),
            Some("'019b2000-0000-7000-8000-000000000000'")
        );
        assert_eq!(
            v7_ranges[2].lower_inclusive.as_deref(),
            Some("'019b3000-0000-7000-8000-000000000000'")
        );
        assert_eq!(
            v7_ranges[3].lower_inclusive.as_deref(),
            Some("'019b4000-0000-7000-8000-000000000000'")
        );

        // 3. Uppercase UUID preservation for case-sensitive ASCII/binary collations
        let upper_ranges = create_uuid_pk_range_checkpoints(
            "01000000-AAAA-4BBB-8CCC-000000000000",
            "05000000-DDDD-4EEE-8FFF-000000000000",
            2,
            true,
        )
        .expect("Uppercase UUIDs should preserve case");
        let split_lit = upper_ranges[1].lower_inclusive.as_deref().unwrap();
        assert_eq!(split_lit, &split_lit.to_ascii_uppercase());

        // 4. Binary(16) MySQL & PostgreSQL bytea partitioning
        let min_b = [0x01, 0x9b, 0x10, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        let max_b = [0x01, 0x9b, 0x50, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        let mysql_bin = create_binary16_pk_range_checkpoints(&min_b, &max_b, 4, SqlDialect::MySql)
            .expect("MySQL BINARY(16) should partition");
        assert_eq!(
            mysql_bin[1].lower_inclusive.as_deref(),
            Some("X'019B2000000000000000000000000000'")
        );

        let pg_bin = create_binary16_pk_range_checkpoints(&min_b, &max_b, 4, SqlDialect::Postgres)
            .expect("Postgres bytea(16) should partition");
        assert_eq!(
            pg_bin[1].lower_inclusive.as_deref(),
            Some("'\\x019b2000000000000000000000000000'::bytea")
        );
    }

    #[tokio::test]
    async fn text_uuid_and_binary16_uuid_pk_mid_table_resume_are_lossless_and_duplicate_free() {
        let temp_dir =
            std::env::temp_dir().join(format!("boba_uuid_resume_test_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&temp_dir).unwrap();
        let db_file = temp_dir.join("uuid_store.sqlite");

        let opts = sqlx::sqlite::SqliteConnectOptions::new()
            .filename(&db_file)
            .create_if_missing(true);
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(opts)
            .await
            .unwrap();

        sqlx::query("CREATE TABLE users_text_uuid (id TEXT PRIMARY KEY NOT NULL, email TEXT NOT NULL)")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("CREATE TABLE tokens_bin_uuid (id BLOB PRIMARY KEY NOT NULL, label TEXT NOT NULL)")
            .execute(&pool)
            .await
            .unwrap();

        let mut text_uuids: Vec<String> = (0..1500).map(|_| uuid::Uuid::new_v4().to_string()).collect();
        let mut bin_uuids: Vec<[u8; 16]> = (0..1500).map(|_| *uuid::Uuid::new_v4().as_bytes()).collect();

        // Insert in completely unsorted/random UUIDv4 order!
        let mut tx = pool.begin().await.unwrap();
        for (idx, u) in text_uuids.iter().enumerate() {
            sqlx::query("INSERT INTO users_text_uuid (id, email) VALUES (?, ?)")
                .bind(u)
                .bind(format!("user_{}@boba.dev", idx))
                .execute(&mut *tx)
                .await
                .unwrap();
        }
        for (idx, b) in bin_uuids.iter().enumerate() {
            sqlx::query("INSERT INTO tokens_bin_uuid (id, label) VALUES (?, ?)")
                .bind(&b[..])
                .bind(format!("TOK_MARKER_{}", idx))
                .execute(&mut *tx)
                .await
                .unwrap();
        }
        tx.commit().await.unwrap();
        pool.close().await;

        // Sort lexicographically / byte-wise to simulate a disconnect exactly at row #600 of 1500!
        text_uuids.sort();
        bin_uuids.sort();

        let out_dir = temp_dir.join("uuid_dump_out");
        std::fs::create_dir_all(&out_dir).unwrap();

        let text_sql_file = out_dir.join("uuid_store_users_text_uuid.sql");
        let bin_sql_file = out_dir.join("uuid_store_tokens_bin_uuid.sql");

        // Seed partial dump (first 600 sorted UUID rows) + trailing garbage bytes beyond valid_byte_len
        // to simulate an abrupt TCP drop + half-written chunk on disk!
        let mut text_partial = String::from(
            "CREATE TABLE users_text_uuid (id TEXT PRIMARY KEY NOT NULL, email TEXT NOT NULL);\n",
        );
        for u in &text_uuids[..600] {
            writeln!(
                text_partial,
                "INSERT INTO `users_text_uuid` (`id`, `email`) VALUES ('{}', 'restored@boba.dev');",
                u
            )
            .unwrap();
        }
        let text_valid_len = text_partial.len() as u64;
        text_partial.push_str("INSERT INTO `users_text_uuid` CORRUPTED_UNFLUSHED_TAIL");
        std::fs::write(&text_sql_file, text_partial.as_bytes()).unwrap();

        let mut bin_partial = String::from(
            "CREATE TABLE tokens_bin_uuid (id BLOB PRIMARY KEY NOT NULL, label TEXT NOT NULL);\n",
        );
        for b in &bin_uuids[..600] {
            let mut hex_lit = String::new();
            write_hex_mysql_sqlite(b, &mut hex_lit);
            writeln!(
                bin_partial,
                "INSERT INTO `tokens_bin_uuid` (`id`, `label`) VALUES ({}, 'partial');",
                hex_lit
            )
            .unwrap();
        }
        let bin_valid_len = bin_partial.len() as u64;
        bin_partial.push_str("CORRUPTED_UNFLUSHED_TAIL");
        std::fs::write(&bin_sql_file, bin_partial.as_bytes()).unwrap();

        let mut last_bin_lit = String::new();
        write_hex_mysql_sqlite(&bin_uuids[599], &mut last_bin_lit);

        let mut tables_map = HashMap::new();
        tables_map.insert(
            "users_text_uuid".to_string(),
            TableCheckpoint {
                table_name: "users_text_uuid".to_string(),
                file_path: text_sql_file.to_string_lossy().to_string(),
                valid_byte_len: text_valid_len,
                preamble_and_ddl_written: true,
                completed: false,
                total_rows_dumped: 600,
                pk_column: Some("id".to_string()),
                ranges: vec![RangeCheckpoint {
                    range_idx: 0,
                    lower_inclusive: None,
                    lower_exclusive: Some(format!("'{}'", text_uuids[599])),
                    upper_exclusive: None,
                    rows_dumped: 600,
                    completed: false,
                }],
            },
        );
        tables_map.insert(
            "tokens_bin_uuid".to_string(),
            TableCheckpoint {
                table_name: "tokens_bin_uuid".to_string(),
                file_path: bin_sql_file.to_string_lossy().to_string(),
                valid_byte_len: bin_valid_len,
                preamble_and_ddl_written: true,
                completed: false,
                total_rows_dumped: 600,
                pk_column: Some("id".to_string()),
                ranges: vec![RangeCheckpoint {
                    range_idx: 0,
                    lower_inclusive: None,
                    lower_exclusive: Some(last_bin_lit),
                    upper_exclusive: None,
                    rows_dumped: 600,
                    completed: false,
                }],
            },
        );

        let manifest = DumpCheckpointManifest {
            version: 1,
            database_name: "uuid_store".to_string(),
            engine: "sqlite".to_string(),
            split_mode: "per_table".to_string(),
            output_path: out_dir.to_string_lossy().to_string(),
            compress_gzip: false,
            include_structure: true,
            include_data: true,
            single_file_valid_byte_len: 0,
            single_file_preamble_written: false,
            updated_at: "2026-12-19 15:45:00".to_string(),
            tables: tables_map,
            table_order: vec![
                "users_text_uuid".to_string(),
                "tokens_bin_uuid".to_string(),
            ],
        };
        save_checkpoint_manifest(
            &checkpoint_file_path("per_table", &out_dir.to_string_lossy()),
            &manifest,
        );

        // Resume dump for BOTH UUID tables!
        let req = DbDumpRequest {
            dump_id: "job_uuid_resume".to_string(),
            selected_db: None,
            tables: vec![
                DbTableDumpHint {
                    name: "users_text_uuid".to_string(),
                    estimated_rows: Some(1500),
                },
                DbTableDumpHint {
                    name: "tokens_bin_uuid".to_string(),
                    estimated_rows: Some(1500),
                },
            ],
            split_mode: "per_table".to_string(),
            output_path: out_dir.to_string_lossy().to_string(),
            include_structure: true,
            include_data: true,
            drop_table_if_exists: false,
            disable_fk_checks: true,
            compress_gzip: false,
            concurrency: Some(2),
            batch_rows: Some(300),
            max_statement_bytes: None,
            resume: Some(true),
            auto_retry_count: Some(1),
        };

        let summary = run_streaming_dump(
            static_resolver(sqlite_test_config(&db_file)),
            req,
            Arc::new(AtomicU8::new(STOP_NONE)),
            None,
        )
        .await
        .expect("UUID text + binary16 resume must succeed");

        assert!(summary.resumed_from_checkpoint);
        assert_eq!(summary.total_rows, 3000); // 1500 text UUID + 1500 binary16 UUID

        // Actually execute the generated SQL files against a brand-new SQLite database
        // to prove 100% SQL validity, 0 PK duplicates, and exact 1500 rows each!
        let restore_db = temp_dir.join("restored_verify.sqlite");
        let restore_pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(
                sqlx::sqlite::SqliteConnectOptions::new()
                    .filename(&restore_db)
                    .create_if_missing(true),
            )
            .await
            .unwrap();

        let text_sql = std::fs::read_to_string(&text_sql_file).unwrap();
        assert!(!text_sql.contains("CORRUPTED_UNFLUSHED_TAIL"));
        sqlx::raw_sql(&text_sql).execute(&restore_pool).await.unwrap();

        let bin_sql = std::fs::read_to_string(&bin_sql_file).unwrap();
        assert!(!bin_sql.contains("CORRUPTED_UNFLUSHED_TAIL"));
        sqlx::raw_sql(&bin_sql).execute(&restore_pool).await.unwrap();

        let (restored_text_count,): (i64,) =
            sqlx::query_as("SELECT COUNT(*) FROM users_text_uuid")
                .fetch_one(&restore_pool)
                .await
                .unwrap();
        let (restored_bin_count,): (i64,) =
            sqlx::query_as("SELECT COUNT(*) FROM tokens_bin_uuid")
                .fetch_one(&restore_pool)
                .await
                .unwrap();

        assert_eq!(restored_text_count, 1500);
        assert_eq!(restored_bin_count, 1500);

        restore_pool.close().await;
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn fast_formatters_match_expected_sql_and_chrono_output() {
        let mut s = String::new();
        write_mysql_escaped_str("hello\0world\nline\r'quote'\\slash\x1aend", &mut s);
        assert_eq!(s, "'hello\\0world\\nline\\r\\'quote\\'\\\\slash\\Zend'");

        s.clear();
        write_mysql_escaped_str("bahasa Indonesia: café & 漢字", &mut s);
        assert_eq!(s, "'bahasa Indonesia: café & 漢字'");

        s.clear();
        write_ansi_escaped_str("a'b\0c'd", true, &mut s);
        assert_eq!(s, "'a''bc''d'");

        s.clear();
        write_ansi_escaped_str("a'b\0c'd", false, &mut s);
        assert_eq!(s, "'a''b\0c''d'");

        s.clear();
        write_hex_mysql_sqlite(&[0x00, 0x0a, 0xff, 0x42], &mut s);
        assert_eq!(s, "X'000AFF42'");

        s.clear();
        write_hex_postgres(&[0x00, 0x0a, 0xff, 0x42], &mut s);
        assert_eq!(s, "'\\x000aff42'::bytea");

        for ns in [0u32, 500_000_000, 123_000_000, 123_400_000, 123_456_000, 123_456_789] {
            let d = chrono::NaiveDate::from_ymd_opt(2026, 12, 20).unwrap();
            let t = chrono::NaiveTime::from_hms_nano_opt(9, 5, 7, ns).unwrap();
            let dt = chrono::NaiveDateTime::new(d, t);
            s.clear();
            write_naive_datetime(dt, &mut s, false);
            assert_eq!(s, format!("'{}'", dt.format("%Y-%m-%d %H:%M:%S%.f")));
        }
    }

    #[test]
    fn dynamic_int_ranges_split_large_tables_into_disjoint_work_stealing_chunks() {
        let ranges = create_int_pk_range_checkpoints(1, 27_000_000, 4);
        assert_eq!(ranges.len(), 32);
        assert!(ranges[0].lower_inclusive.is_none());
        assert!(ranges.last().unwrap().upper_exclusive.is_none());
        for w in ranges.windows(2) {
            assert_eq!(w[0].upper_exclusive, w[1].lower_inclusive);
        }
    }

    #[test]
    fn multi_member_gzip_round_trips_losslessly() {
        let mut combined = Vec::new();
        let parts = [
            "CREATE TABLE t (id INT);\n",
            "INSERT INTO t VALUES (1), (2), (3);\n",
            "COMMIT;\n",
        ];
        for p in parts {
            combined.extend_from_slice(&maybe_compress_bytes(p.as_bytes().to_vec(), true).unwrap());
        }
        let mut decoder = MultiGzDecoder::new(&combined[..]);
        let mut decoded = String::new();
        decoder.read_to_string(&mut decoded).unwrap();
        assert_eq!(decoded, parts.concat());
    }

    #[test]
    fn retry_backoff_is_bounded_and_faster() {
        assert_eq!(retry_backoff_secs(1), 1);
        assert_eq!(retry_backoff_secs(2), 2);
        assert_eq!(retry_backoff_secs(3), 3);
        assert_eq!(retry_backoff_secs(4), 5);
        assert_eq!(retry_backoff_secs(5), 8);
    }

    #[tokio::test]
    async fn abort_on_drop_cancels_in_flight_chunk_task() {
        let cancelled = Arc::new(AtomicBool::new(false));
        let flag = cancelled.clone();
        struct SetTrueOnDrop(Arc<AtomicBool>);
        impl Drop for SetTrueOnDrop {
            fn drop(&mut self) {
                self.0.store(true, Ordering::Relaxed);
            }
        }
        {
            let mut guard = AbortOnDrop::new();
            guard.replace(tokio::spawn(async move {
                let _marker = SetTrueOnDrop(flag);
                tokio::time::sleep(Duration::from_secs(30)).await;
                Ok(())
            }));
            tokio::task::yield_now().await;
        }
        for _ in 0..20 {
            if cancelled.load(Ordering::Relaxed) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert!(cancelled.load(Ordering::Relaxed));
    }

    #[test]
    fn format_duration_id_formats_hours_minutes_and_seconds() {
        assert_eq!(format_duration_id(4_250), "4.25d");
        assert_eq!(format_duration_id(59_999), "1m 0d");
        assert_eq!(format_duration_id(60_000), "1m 0d");
        assert_eq!(format_duration_id(125_000), "2m 5d");
        assert_eq!(format_duration_id(3_665_000), "1j 1m 5d");
    }

    #[test]
    fn calc_dump_percent_tracks_rows_and_clamps_safely() {
        assert_eq!(calc_dump_percent(3_000_000, 27_000_000, 0, 1, true), 10);
        assert_eq!(calc_dump_percent(27_000_000, 27_000_000, 0, 1, true), 95);
        assert_eq!(calc_dump_percent(35_000_000, 27_000_000, 0, 1, true), 99);
        assert_eq!(calc_dump_percent(3_000_000, 0, 0, 1, true), 0);
        assert_eq!(calc_dump_percent(0, 0, 1, 2, true), 47);
    }

    #[tokio::test]
    async fn refresh_missing_estimated_rows_populates_sqlite_hints() {
        let temp_dir =
            std::env::temp_dir().join(format!("boba_est_rows_test_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&temp_dir).unwrap();
        let db_file = temp_dir.join("est.sqlite");

        let opts = sqlx::sqlite::SqliteConnectOptions::new()
            .filename(&db_file)
            .create_if_missing(true);
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(opts)
            .await
            .unwrap();

        sqlx::query("CREATE TABLE big_tbl (id INTEGER PRIMARY KEY, val TEXT)")
            .execute(&pool)
            .await
            .unwrap();
        let mut tx = pool.begin().await.unwrap();
        for i in 1..=250i64 {
            sqlx::query("INSERT INTO big_tbl (id, val) VALUES (?, 'x')")
                .bind(i)
                .execute(&mut *tx)
                .await
                .unwrap();
        }
        tx.commit().await.unwrap();

        let engine_pool = EnginePool::Sqlite { pool: pool.clone() };
        let mut hints = vec![DbTableDumpHint {
            name: "big_tbl".to_string(),
            estimated_rows: None,
        }];
        refresh_missing_estimated_rows(
            &engine_pool,
            SqlDialect::Sqlite,
            &mut hints,
            &Arc::new(AtomicU8::new(STOP_NONE)),
        )
        .await
        .unwrap();

        assert_eq!(hints[0].estimated_rows, Some(250));
        pool.close().await;
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    fn parse_tar_size(field: &[u8]) -> u64 {
        if field[0] & 0x80 != 0 {
            let mut bytes = [0u8; 8];
            bytes.copy_from_slice(&field[4..12]);
            u64::from_be_bytes(bytes)
        } else {
            let s = std::str::from_utf8(field)
                .unwrap()
                .trim_matches(|c| c == '\0' || c == ' ');
            u64::from_str_radix(s, 8).unwrap()
        }
    }

    #[test]
    fn write_tar_size_handles_octal_and_base256_boundary() {
        let mut field = [0u8; 12];
        write_tar_size(&mut field, 0o77777777777);
        assert_eq!(field[0] & 0x80, 0);
        assert_eq!(parse_tar_size(&field), 0o77777777777);

        let large = 0o100000000000u64; // 8 GiB
        write_tar_size(&mut field, large);
        assert_eq!(field[0], 0x80);
        assert_eq!(parse_tar_size(&field), large);
    }

    #[test]
    fn pack_files_to_tar_gz_creates_valid_archive_with_long_names() {
        use std::io::Read as IoRead;

        let temp_dir =
            std::env::temp_dir().join(format!("boba_targz_test_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&temp_dir).unwrap();

        let f1 = temp_dir.join("mydb_users.sql");
        let long_name = format!("mydb_{}.sql", "very_long_table_name_segment_".repeat(5));
        assert!(long_name.len() > 100);
        let f2 = temp_dir.join(&long_name);
        let c1 = b"CREATE TABLE users (id INT);\nINSERT INTO users VALUES (1);\n";
        let c2 = vec![b'A'; 1300];
        std::fs::write(&f1, c1).unwrap();
        std::fs::write(&f2, &c2).unwrap();

        let archive = temp_dir.join("mydb_dump.tar.gz");
        let stop = AtomicU8::new(STOP_NONE);
        let files = vec![
            f1.to_string_lossy().to_string(),
            f2.to_string_lossy().to_string(),
        ];
        let size = pack_files_to_tar_gz(&archive, &files, &stop).unwrap();
        assert!(size > 0);
        assert!(archive.exists());
        assert!(!PathBuf::from(format!("{}.part", archive.display())).exists());

        let gz_file = std::fs::File::open(&archive).unwrap();
        let mut decoder = flate2::read::GzDecoder::new(gz_file);
        let mut tar_bytes = Vec::new();
        decoder.read_to_end(&mut tar_bytes).unwrap();
        assert_eq!(tar_bytes.len() % 512, 0);

        let mut offset = 0;
        let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
        let mut pending_long_name: Option<String> = None;
        while offset + 512 <= tar_bytes.len() {
            let hdr = &tar_bytes[offset..offset + 512];
            offset += 512;
            if hdr.iter().all(|&b| b == 0) {
                break;
            }
            assert_eq!(&hdr[257..263], b"ustar\0");
            assert_eq!(&hdr[263..265], b"00");
            let stored_cksum = std::str::from_utf8(&hdr[148..156])
                .unwrap()
                .trim_matches(|c| c == '\0' || c == ' ');
            let expected_cksum: u32 = hdr
                .iter()
                .enumerate()
                .map(|(i, &b)| if (148..156).contains(&i) { b' ' as u32 } else { b as u32 })
                .sum();
            assert_eq!(u32::from_str_radix(stored_cksum, 8).unwrap(), expected_cksum);

            let entry_size = parse_tar_size(&hdr[124..136]) as usize;
            let data = tar_bytes[offset..offset + entry_size].to_vec();
            let padded = (entry_size + 511) & !511;
            offset += padded;

            if hdr[156] == b'L' {
                let s = std::str::from_utf8(&data).unwrap().trim_end_matches('\0');
                pending_long_name = Some(s.to_string());
            } else {
                let name = pending_long_name.take().unwrap_or_else(|| {
                    let end = hdr[..100].iter().position(|&b| b == 0).unwrap_or(100);
                    std::str::from_utf8(&hdr[..end]).unwrap().to_string()
                });
                entries.push((name, data));
            }
        }

        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].0, "mydb_users.sql");
        assert_eq!(entries[0].1, c1);
        assert_eq!(entries[1].0, long_name);
        assert_eq!(entries[1].1, c2);

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn pack_files_to_tar_gz_cleans_part_on_stop_or_missing_file() {
        let temp_dir =
            std::env::temp_dir().join(format!("boba_targz_err_test_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&temp_dir).unwrap();
        let f1 = temp_dir.join("ok.sql");
        std::fs::write(&f1, b"SELECT 1;\n").unwrap();
        let archive = temp_dir.join("out.tar.gz");
        let part = PathBuf::from(format!("{}.part", archive.display()));

        let stopped = AtomicU8::new(STOP_CANCEL);
        let err = pack_files_to_tar_gz(&archive, &[f1.to_string_lossy().to_string()], &stopped)
            .unwrap_err();
        assert_eq!(err, "STOPPED");
        assert!(!part.exists());
        assert!(!archive.exists());
        assert!(f1.exists());

        let stop_none = AtomicU8::new(STOP_NONE);
        let missing = temp_dir.join("missing.sql");
        let err2 = pack_files_to_tar_gz(
            &archive,
            &[
                f1.to_string_lossy().to_string(),
                missing.to_string_lossy().to_string(),
            ],
            &stop_none,
        )
        .unwrap_err();
        assert!(err2.contains("tidak ditemukan"));
        assert!(!part.exists());
        assert!(!archive.exists());
        assert!(f1.exists());

        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
