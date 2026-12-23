//! Streaming SQL import.
//!
//! The file is never loaded fully into memory: a reader thread splits the
//! (optionally gzip-compressed) script into statements and feeds them through a
//! bounded channel to an async executor that uses ONE dedicated connection,
//! commits in batches, can be paused / cancelled at any moment, reconnects and
//! resumes from the last committed byte offset when the link drops.

use crate::dbms::{DbConnectionConfig, DbmsManager};
use crate::dbms_dump::{ConfigResolver, STOP_CANCEL, STOP_NONE, STOP_PAUSE};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use sqlx::{Connection, Executor};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

const READ_BUF_BYTES: usize = 4 * 1024 * 1024;
const MAX_STATEMENT_BYTES: usize = 256 * 1024 * 1024;
const CHANNEL_STATEMENTS: usize = 32;
const BATCH_MAX_STATEMENTS: usize = 500;
const BATCH_MAX_BYTES: usize = 4 * 1024 * 1024;
const MAX_DYNAMIC_BATCH_BYTES: usize = 16 * 1024 * 1024;
const COMMIT_EVERY_STATEMENTS: u64 = 200;
const COMMIT_EVERY_BYTES: usize = 32 * 1024 * 1024;
const BULK_COMMIT_EVERY_STATEMENTS: u64 = 500;
const BULK_COMMIT_EVERY_BYTES: usize = 128 * 1024 * 1024;
const STATEMENT_TIMEOUT: Duration = Duration::from_secs(15 * 60);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);
const STOP_POLL: Duration = Duration::from_millis(100);
const EMIT_INTERVAL: Duration = Duration::from_millis(250);
const MAX_RECONNECTS: u32 = 5;
const MAX_TOTAL_PROGRESS_RETRIES: u32 = 50;
const RETRY_BACKOFF_SECS: &[u64] = &[1, 2, 3, 5, 8];
const MAX_ERROR_LOG_LINES: u64 = 10_000;
const CSV_DEFAULT_BATCH_ROWS: usize = 2000;
const CSV_BULK_DEFAULT_BATCH_ROWS: usize = 5000;
const CSV_BATCH_MAX_BYTES: usize = 2 * 1024 * 1024;
const CSV_BULK_BATCH_MAX_BYTES: usize = 4 * 1024 * 1024;
const CSV_CHANNEL_BATCHES: usize = 16;
const CSV_COMMIT_EVERY_BATCHES: u64 = 32;
const BULK_CSV_COMMIT_EVERY_BATCHES: u64 = 64;
const CSV_MAX_FIELD_BYTES: usize = 32 * 1024 * 1024;
const CSV_PREVIEW_MAX_BYTES: usize = 64 * 1024;
const CSV_PREVIEW_SAMPLE_ROWS: usize = 5;
const PG_COPY_CHUNK_BYTES: usize = 16 * 1024 * 1024;
const PG_COPY_CHUNK_ROWS: u64 = 100_000;
const PG_COPY_SKIP_CHUNK_BYTES: usize = 4 * 1024 * 1024;
const PG_COPY_SKIP_CHUNK_ROWS: u64 = 25_000;
const PG_COPY_SEND_SLICE_BYTES: usize = 256 * 1024;

// ---------------------------------------------------------------------------
// Public types
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DbImportRequest {
    pub import_id: String,
    pub selected_db: Option<String>,
    pub file_path: String,
    /// Byte offset (in the decompressed stream) to continue from.
    #[serde(default)]
    pub start_offset: Option<u64>,
    #[serde(default)]
    pub disable_fk_checks: bool,
    /// "stop" (default) or "skip"
    #[serde(default)]
    pub on_error: Option<String>,
    /// "sql" (default) or "csv"
    #[serde(default)]
    pub mode: Option<String>,
    /// Target table for CSV import.
    #[serde(default)]
    pub target_table: Option<String>,
    /// Single-byte CSV delimiter (default ",").
    #[serde(default)]
    pub csv_delimiter: Option<String>,
    /// Whether the first CSV row is a header (default true).
    #[serde(default)]
    pub csv_has_header: Option<bool>,
    /// Rows per INSERT batch for CSV import (default 2000).
    #[serde(default)]
    pub csv_batch_rows: Option<usize>,
    /// Convert unquoted empty fields and unquoted NULL to SQL NULL (default true).
    #[serde(default)]
    pub csv_empty_as_null: Option<bool>,
    /// Enable bulk load mode (PG native COPY FROM STDIN for CSV, larger batches/commits, SQLite speed PRAGMAs).
    #[serde(default)]
    pub bulk_load: Option<bool>,
    /// Number of parallel worker connections (1..=4) for bulk SQL/CSV imports on MySQL/MariaDB or PostgreSQL.
    #[serde(default)]
    pub parallel_workers: Option<u8>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CsvPreview {
    pub file_size: u64,
    pub delimiter: String,
    pub headers: Vec<String>,
    pub sample_rows: Vec<Vec<String>>,
    pub is_gzip: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ScannedImportFile {
    pub path: String,
    pub name: String,
    pub size: u64,
    /// "sql" or "csv"
    pub kind: String,
    pub is_gzip: bool,
    pub inferred_table: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DbImportProgressEvent {
    pub import_id: String,
    /// running | reconnecting | paused | cancelled | completed | error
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
}

pub type ImportCallback = Arc<dyn Fn(DbImportProgressEvent) + Send + Sync>;

#[derive(Clone, Debug, Default)]
struct ImportResumeHints {
    confirmed_ranges: Vec<(u64, u64)>,
    maybe_committed_ranges: Vec<(u64, u64)>,
}

static IMPORT_RESUME_HINTS: OnceLock<Mutex<HashMap<String, ImportResumeHints>>> = OnceLock::new();

fn import_resume_hints() -> &'static Mutex<HashMap<String, ImportResumeHints>> {
    IMPORT_RESUME_HINTS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn take_import_resume_hints(import_id: &str) -> ImportResumeHints {
    import_resume_hints()
        .lock()
        .remove(import_id)
        .unwrap_or_default()
}

fn store_import_resume_hints(import_id: &str, hints: ImportResumeHints) {
    if hints.confirmed_ranges.is_empty() && hints.maybe_committed_ranges.is_empty() {
        import_resume_hints().lock().remove(import_id);
        return;
    }
    import_resume_hints()
        .lock()
        .insert(import_id.to_string(), hints);
}

pub fn clear_import_resume_hints(import_id: &str) {
    import_resume_hints().lock().remove(import_id);
}

fn merge_ranges(ranges: &mut Vec<(u64, u64)>, min_end: u64) {
    ranges.retain(|&(s, e)| e > s && e > min_end);
    ranges.sort_unstable_by_key(|&(s, e)| (s, e));
    let mut merged: Vec<(u64, u64)> = Vec::with_capacity(ranges.len());
    for (s, e) in ranges.drain(..) {
        if let Some(last) = merged.last_mut() {
            if s <= last.1 {
                if e > last.1 {
                    last.1 = e;
                }
                continue;
            }
        }
        merged.push((s, e));
    }
    *ranges = merged;
}

fn offset_in_ranges(end_offset: u64, ranges: &[(u64, u64)]) -> bool {
    ranges.iter().any(|&(s, e)| end_offset > s && end_offset <= e)
}

fn ranges_overlap(start: u64, end: u64, ranges: &[(u64, u64)]) -> bool {
    ranges.iter().any(|&(s, e)| start < e && end > s)
}

fn is_mysql_duplicate_entry_msg(dialect: Dialect, err_msg: &str) -> bool {
    if dialect != Dialect::MySql {
        return false;
    }
    let lower = err_msg.to_ascii_lowercase();
    lower.contains("duplicate entry") && (lower.contains("1062") || lower.contains("23000"))
}

fn is_mysql_duplicate_entry_err(dialect: Dialect, err: &sqlx::Error) -> bool {
    is_mysql_duplicate_entry_msg(dialect, &err.to_string())
}

static ACTIVE_IMPORTS: OnceLock<Mutex<HashMap<String, (u64, Arc<AtomicU8>)>>> = OnceLock::new();
static NEXT_IMPORT_EPOCH: AtomicU64 = AtomicU64::new(1);
const STOP_DRAIN_TIMEOUT: Duration = Duration::from_secs(5);

fn active_imports() -> &'static Mutex<HashMap<String, (u64, Arc<AtomicU8>)>> {
    ACTIVE_IMPORTS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Registers a job and returns its unique epoch and stop signal. Fails if the id is already running.
pub fn register_import(import_id: &str) -> Result<(u64, Arc<AtomicU8>), String> {
    let mut map = active_imports().lock();
    if map.contains_key(import_id) {
        return Err("Import dengan ID ini sedang berjalan".to_string());
    }
    let epoch = NEXT_IMPORT_EPOCH.fetch_add(1, Ordering::Relaxed);
    let sig = Arc::new(AtomicU8::new(STOP_NONE));
    map.insert(import_id.to_string(), (epoch, sig.clone()));
    Ok((epoch, sig))
}

pub fn unregister_import_if_matches(import_id: &str, epoch: u64) {
    let mut map = active_imports().lock();
    if let Some((cur_epoch, _)) = map.get(import_id) {
        if *cur_epoch == epoch {
            map.remove(import_id);
        }
    }
}

/// `cancel=false` pauses (keeps resume offset), `cancel=true` aborts.
pub fn stop_import(import_id: &str, cancel: bool) -> bool {
    if let Some((_, sig)) = active_imports().lock().get(import_id) {
        let v = if cancel { STOP_CANCEL } else { STOP_PAUSE };
        // never downgrade a cancel into a pause
        let _ = sig.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |cur| {
            if cur == STOP_CANCEL {
                None
            } else {
                Some(v)
            }
        });
        true
    } else {
        false
    }
}

/// Classify a filename as an importable SQL/CSV file and derive a default table name.
pub fn classify_import_file_name(name: &str) -> Option<(&'static str, bool, String)> {
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".import-errors.log")
        || lower.ends_with(".checkpoint")
        || lower.ends_with(".json")
        || lower.ends_with(".tmp")
        || lower.ends_with(".part")
    {
        return None;
    }
    let (kind, is_gzip, strip_len) = if lower.ends_with(".tar.gz") {
        ("sql", true, 7)
    } else if lower.ends_with(".tgz") {
        ("sql", true, 4)
    } else if lower.ends_with(".sql.gz") {
        ("sql", true, 7)
    } else if lower.ends_with(".sql") {
        ("sql", false, 4)
    } else if lower.ends_with(".csv.gz") {
        ("csv", true, 7)
    } else if lower.ends_with(".csv") {
        ("csv", false, 4)
    } else {
        return None;
    };
    let stem_len = name.len().saturating_sub(strip_len);
    let stem = name[..stem_len].trim();
    let inferred = stem
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect::<String>()
        .trim_matches('_')
        .to_string();
    Some((kind, is_gzip, inferred))
}

/// Scan a directory (non-recursive) for `.sql`, `.sql.gz`, `.tar.gz`, `.tgz`, `.csv`, and `.csv.gz` files.
pub fn scan_import_folder(folder_path: &str) -> Result<Vec<ScannedImportFile>, String> {
    let entries = std::fs::read_dir(folder_path)
        .map_err(|e| format!("Gagal membaca folder '{}': {}", folder_path, e))?;
    let mut files = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name_os) = path.file_name() else {
            continue;
        };
        let name = name_os.to_string_lossy().to_string();
        let Some((kind, is_gzip, inferred_table)) = classify_import_file_name(&name) else {
            continue;
        };
        let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
        files.push(ScannedImportFile {
            path: path.to_string_lossy().to_string(),
            name,
            size,
            kind: kind.to_string(),
            is_gzip,
            inferred_table,
        });
    }
    files.sort_by(|a, b| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()));
    Ok(files)
}

/// Inspect explicit file paths for SQL/CSV import metadata (size, kind, gzip, inferred table).
pub fn inspect_import_files(paths: &[String]) -> Vec<ScannedImportFile> {
    let mut out = Vec::with_capacity(paths.len());
    for p in paths {
        let path = std::path::Path::new(p);
        let Ok(meta) = std::fs::metadata(path) else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let Some(name_os) = path.file_name() else {
            continue;
        };
        let name = name_os.to_string_lossy().to_string();
        let Some((kind, is_gzip, inferred_table)) = classify_import_file_name(&name) else {
            continue;
        };
        out.push(ScannedImportFile {
            path: p.clone(),
            name,
            size: meta.len(),
            kind: kind.to_string(),
            is_gzip,
            inferred_table,
        });
    }
    out
}

// ---------------------------------------------------------------------------
// Statement splitter (byte based, streaming)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dialect {
    MySql,
    Postgres,
    Sqlite,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum St {
    Normal,
    Single,
    AfterSingleQuote,
    Double,
    Backtick,
    LineComment,
    Block,
    DollarTag,
    DollarBody,
}

struct Splitter {
    dialect: Dialect,
    buf: Vec<u8>,
    st: St,
    has_content: bool,
    esc: bool,
    pg_escape_str: bool,
    cand: u8,
    star: bool,
    block_first: bool,
    block_depth: u32,
    sqlite_word: Vec<u8>,
    sqlite_trigger_seen: bool,
    sqlite_begin_depth: u32,
    tag: Vec<u8>,
    closing: Vec<u8>,
    body_start: usize,
    at_file_start: bool,
}

impl Splitter {
    fn new(dialect: Dialect, at_file_start: bool) -> Self {
        Self {
            dialect,
            buf: Vec::with_capacity(64 * 1024),
            st: St::Normal,
            has_content: false,
            esc: false,
            pg_escape_str: false,
            cand: 0,
            star: false,
            block_first: false,
            block_depth: 0,
            sqlite_word: Vec::new(),
            sqlite_trigger_seen: false,
            sqlite_begin_depth: 0,
            tag: Vec::new(),
            closing: Vec::new(),
            body_start: 0,
            at_file_start,
        }
    }

    /// Feeds a byte. Returns true when the byte terminated a statement.
    fn feed(&mut self, b: u8) -> bool {
        if matches!(self.st, St::Normal)
            && !self.has_content
            && self.cand == 0
            && b.is_ascii_whitespace()
        {
            return false;
        }
        self.buf.push(b);
        match self.st {
            St::Normal => self.normal(b),
            St::Single | St::Double => {
                let allows_backslash = self.dialect == Dialect::MySql
                    || (self.st == St::Single && self.pg_escape_str);
                if self.esc {
                    self.esc = false;
                } else if allows_backslash && b == b'\\' {
                    self.esc = true;
                } else if self.st == St::Single && b == b'\'' {
                    // Wait one byte to distinguish closing quote from doubled '' inside E'...'
                    self.st = St::AfterSingleQuote;
                } else if self.st == St::Double && b == b'"' {
                    self.st = St::Normal;
                    self.pg_escape_str = false;
                }
                false
            }
            St::AfterSingleQuote => {
                if b == b'\'' {
                    // Doubled quote stays inside the same literal (preserving pg_escape_str)
                    self.st = St::Single;
                    false
                } else {
                    self.st = St::Normal;
                    self.pg_escape_str = false;
                    self.normal(b)
                }
            }
            St::Backtick => {
                if b == b'`' {
                    self.st = St::Normal;
                }
                false
            }
            St::LineComment => {
                if b == b'\n' {
                    self.st = St::Normal;
                }
                false
            }
            St::Block => {
                if self.block_first {
                    self.block_first = false;
                    if b == b'!' {
                        // MySQL conditional comment is executable content
                        self.has_content = true;
                    }
                    self.cand = if b == b'/' { b'/' } else { 0 };
                    self.star = b == b'*';
                } else if self.dialect == Dialect::Postgres && self.cand == b'/' && b == b'*' {
                    self.cand = 0;
                    self.block_depth += 1;
                    self.star = false;
                } else if self.star && b == b'/' {
                    self.star = false;
                    self.cand = 0;
                    if self.dialect == Dialect::Postgres && self.block_depth > 1 {
                        self.block_depth -= 1;
                    } else {
                        self.st = St::Normal;
                        self.block_depth = 0;
                    }
                } else {
                    self.cand = if b == b'/' { b'/' } else { 0 };
                    self.star = b == b'*';
                }
                false
            }
            St::DollarTag => {
                if b == b'$' {
                    self.closing.clear();
                    self.closing.reserve(self.tag.len() + 2);
                    self.closing.push(b'$');
                    self.closing.extend_from_slice(&self.tag);
                    self.closing.push(b'$');
                    self.body_start = self.buf.len();
                    self.st = St::DollarBody;
                    false
                } else if b.is_ascii_alphanumeric() || b == b'_' {
                    if self.tag.is_empty() && b.is_ascii_digit() {
                        // $1 style parameter, not a dollar quote
                        self.st = St::Normal;
                        return self.normal(b);
                    }
                    self.tag.push(b);
                    false
                } else {
                    self.st = St::Normal;
                    self.normal(b)
                }
            }
            St::DollarBody => {
                if b == b'$'
                    && self.buf.len() >= self.body_start + self.closing.len()
                    && self.buf.ends_with(&self.closing)
                {
                    self.st = St::Normal;
                }
                false
            }
        }
    }

    fn normal(&mut self, b: u8) -> bool {
        if self.cand != 0 {
            let c = self.cand;
            self.cand = 0;
            if c == b'-' && b == b'-' {
                self.st = St::LineComment;
                return false;
            }
            if c == b'/' && b == b'*' {
                self.st = St::Block;
                self.block_first = true;
                self.block_depth = 1;
                self.star = false;
                return false;
            }
            self.has_content = true;
        }
        if self.dialect == Dialect::Sqlite {
            if b.is_ascii_alphanumeric() || b == b'_' {
                self.sqlite_word.push(b.to_ascii_uppercase());
            } else if !self.sqlite_word.is_empty() {
                match self.sqlite_word.as_slice() {
                    b"TRIGGER" => self.sqlite_trigger_seen = true,
                    b"BEGIN" | b"CASE" if self.sqlite_trigger_seen => self.sqlite_begin_depth += 1,
                    b"END" if self.sqlite_trigger_seen && self.sqlite_begin_depth > 0 => {
                        self.sqlite_begin_depth -= 1;
                    }
                    _ => {}
                }
                self.sqlite_word.clear();
            }
        }
        match b {
            b';' => {
                if self.dialect == Dialect::Sqlite && self.sqlite_trigger_seen && self.sqlite_begin_depth > 0 {
                    self.has_content = true;
                    return false;
                }
                return true;
            }
            b'\'' => {
                // Detect PostgreSQL E'...' / e'...' escape string literal
                let is_pg_e = self.dialect == Dialect::Postgres && {
                    let len = self.buf.len();
                    if len >= 2 && matches!(self.buf[len - 2], b'E' | b'e') {
                        len < 3
                            || !(self.buf[len - 3].is_ascii_alphanumeric()
                                || self.buf[len - 3] == b'_')
                    } else {
                        false
                    }
                };
                self.st = St::Single;
                self.pg_escape_str = is_pg_e;
                self.has_content = true;
                self.esc = false;
            }
            b'"' => {
                self.st = St::Double;
                self.pg_escape_str = false;
                self.has_content = true;
                self.esc = false;
            }
            b'`' if self.dialect != Dialect::Postgres => {
                self.st = St::Backtick;
                self.has_content = true;
            }
            b'-' | b'/' => self.cand = b,
            b'#' if self.dialect == Dialect::MySql => self.st = St::LineComment,
            b'$' if self.dialect == Dialect::Postgres => {
                // Do not start dollar-quoting in the middle of an identifier like col$a$b
                let prev_is_ident = self.buf.len() >= 2
                    && (self.buf[self.buf.len() - 2].is_ascii_alphanumeric()
                        || self.buf[self.buf.len() - 2] == b'_');
                if !prev_is_ident {
                    self.st = St::DollarTag;
                    self.tag.clear();
                }
                self.has_content = true;
            }
            0xEF | 0xBB | 0xBF if self.at_file_start && self.buf.len() <= 3 => {}
            _ if b.is_ascii_whitespace() => {}
            _ => self.has_content = true,
        }
        false
    }

    /// Takes the pending statement text (without trailing `;`), if any.
    fn take(&mut self) -> Option<String> {
        let had = self.has_content;
        let mut bytes = std::mem::take(&mut self.buf);
        self.st = St::Normal;
        self.has_content = false;
        self.esc = false;
        self.pg_escape_str = false;
        self.cand = 0;
        self.star = false;
        self.block_first = false;
        self.block_depth = 0;
        self.sqlite_word.clear();
        self.sqlite_trigger_seen = false;
        self.sqlite_begin_depth = 0;
        self.tag.clear();
        self.closing.clear();
        self.at_file_start = false;
        if !had {
            return None;
        }
        if bytes.last() == Some(&b';') {
            bytes.pop();
        }
        // Fast zero-copy path for valid UTF-8 statements (saves a multi-MB clone per INSERT).
        let mut start = 0usize;
        let mut end = bytes.len();
        while start < end && bytes[start].is_ascii_whitespace() {
            start += 1;
        }
        if bytes[start..end].starts_with(&[0xEF, 0xBB, 0xBF]) {
            start += 3;
            while start < end && bytes[start].is_ascii_whitespace() {
                start += 1;
            }
        }
        while end > start && bytes[end - 1].is_ascii_whitespace() {
            end -= 1;
        }
        if start >= end {
            return None;
        }
        bytes.truncate(end);
        if start > 0 {
            bytes.drain(..start);
        }
        match String::from_utf8(bytes) {
            Ok(s) => Some(s),
            Err(e) => {
                let s = String::from_utf8_lossy(e.as_bytes());
                let t = s.trim().trim_start_matches('\u{feff}').trim();
                (!t.is_empty()).then(|| t.to_string())
            }
        }
    }
}

#[inline]
fn is_normal_special(b: u8) -> bool {
    matches!(
        b,
        b';' | b'\'' | b'"' | b'`' | b'-' | b'/' | b'#' | b'$'
    )
}

/// Splits `reader` into statements. `on_stmt(sql, end_offset)` returns false to stop.
/// `start_offset` is the absolute offset of the first byte of `reader`.
pub fn split_stream<R: BufRead>(
    mut reader: R,
    start_offset: u64,
    dialect: Dialect,
    mut on_stmt: impl FnMut(String, u64) -> bool,
) -> Result<(), String> {
    let mut sp = Splitter::new(dialect, start_offset == 0);
    let mut offset = start_offset;
    loop {
        let chunk = match reader.fill_buf() {
            Ok(c) => c,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(format!("Gagal membaca file: {}", e)),
        };
        if chunk.is_empty() {
            break;
        }
        let n = chunk.len();
        let mut i = 0usize;
        while i < n {
            // Fast SIMD / bulk-copy paths for long quoted strings, comments, and normal runs.
            let rest = &chunk[i..];
            let jumped = match sp.st {
                St::Single if !sp.esc => {
                    let hit = if dialect == Dialect::MySql || sp.pg_escape_str {
                        memchr::memchr2(b'\'', b'\\', rest)
                    } else {
                        memchr::memchr(b'\'', rest)
                    };
                    let copy_len = hit.unwrap_or(rest.len());
                    if copy_len > 0 {
                        sp.buf.extend_from_slice(&rest[..copy_len]);
                        i += copy_len;
                        true
                    } else {
                        false
                    }
                }
                St::Double if !sp.esc => {
                    let hit = if dialect == Dialect::MySql {
                        memchr::memchr2(b'"', b'\\', rest)
                    } else {
                        memchr::memchr(b'"', rest)
                    };
                    let copy_len = hit.unwrap_or(rest.len());
                    if copy_len > 0 {
                        sp.buf.extend_from_slice(&rest[..copy_len]);
                        i += copy_len;
                        true
                    } else {
                        false
                    }
                }
                St::Backtick => {
                    let copy_len = memchr::memchr(b'`', rest).unwrap_or(rest.len());
                    if copy_len > 0 {
                        sp.buf.extend_from_slice(&rest[..copy_len]);
                        i += copy_len;
                        true
                    } else {
                        false
                    }
                }
                St::LineComment => {
                    let copy_len = memchr::memchr(b'\n', rest).unwrap_or(rest.len());
                    if copy_len > 0 {
                        sp.buf.extend_from_slice(&rest[..copy_len]);
                        i += copy_len;
                        true
                    } else {
                        false
                    }
                }
                St::Normal if sp.cand == 0 && sp.has_content && !(sp.at_file_start && sp.buf.len() < 3) => {
                    let mut k = 0usize;
                    while k < rest.len() && !is_normal_special(rest[k]) {
                        k += 1;
                    }
                    if k > 0 {
                        sp.buf.extend_from_slice(&rest[..k]);
                        i += k;
                        true
                    } else {
                        false
                    }
                }
                _ => false,
            };
            if jumped {
                if sp.buf.len() > MAX_STATEMENT_BYTES {
                    return Err(format!(
                        "Statement terlalu besar (> {} MB) di sekitar offset {}",
                        MAX_STATEMENT_BYTES / 1024 / 1024,
                        offset + i as u64
                    ));
                }
                continue;
            }

            let b = chunk[i];
            if sp.feed(b) {
                if let Some(s) = sp.take() {
                    if !on_stmt(s, offset + i as u64 + 1) {
                        return Ok(());
                    }
                }
            } else if sp.buf.len() > MAX_STATEMENT_BYTES {
                return Err(format!(
                    "Statement terlalu besar (> {} MB) di sekitar offset {}",
                    MAX_STATEMENT_BYTES / 1024 / 1024,
                    offset + i as u64
                ));
            }
            i += 1;
        }
        offset += n as u64;
        reader.consume(n);
    }
    if let Some(s) = sp.take() {
        let _ = on_stmt(s, offset);
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// File reader thread
// ---------------------------------------------------------------------------

struct CountingRead<R> {
    inner: R,
    pos: Arc<AtomicU64>,
}

impl<R: Read> Read for CountingRead<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.pos.fetch_add(n as u64, Ordering::Relaxed);
        Ok(n)
    }
}

struct Stmt {
    sql: String,
    end_offset: u64,
}

enum ReaderMsg {
    Stmt(Stmt),
    Eof,
    Err(String),
}

fn is_tar_gz_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    lower.ends_with(".tar.gz") || lower.ends_with(".tgz")
}

fn read_exact_or_eof<R: Read>(reader: &mut R, buf: &mut [u8]) -> std::io::Result<bool> {
    let mut filled = 0;
    while filled < buf.len() {
        match reader.read(&mut buf[filled..]) {
            Ok(0) => {
                if filled == 0 {
                    return Ok(false);
                }
                return Err(std::io::Error::new(
                    std::io::ErrorKind::UnexpectedEof,
                    "Arsip tar terpotong saat membaca header",
                ));
            }
            Ok(n) => filled += n,
            Err(ref e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(true)
}

fn parse_tar_octal(field: &[u8]) -> Result<u64, std::io::Error> {
    let mut val: u64 = 0;
    let mut started = false;
    for &b in field {
        if b == 0 || b == b' ' {
            if started {
                break;
            }
            continue;
        }
        if !b.is_ascii_digit() || b >= b'8' {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Field oktal pada header tar tidak valid",
            ));
        }
        started = true;
        val = val
            .checked_mul(8)
            .and_then(|v| v.checked_add((b - b'0') as u64))
            .ok_or_else(|| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "Nilai oktal header tar overflow",
                )
            })?;
    }
    Ok(val)
}

fn parse_tar_size(field: &[u8]) -> Result<u64, std::io::Error> {
    if let Some(&first) = field.first() {
        if first & 0x80 != 0 {
            if first & 0x40 != 0 {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "Ukuran file tar negatif tidak didukung",
                ));
            }
            let mut val: u64 = (first & 0x7f) as u64;
            for &b in &field[1..] {
                val = val
                    .checked_shl(8)
                    .and_then(|v| v.checked_add(b as u64))
                    .ok_or_else(|| {
                        std::io::Error::new(
                            std::io::ErrorKind::InvalidData,
                            "Ukuran file tar base-256 overflow",
                        )
                    })?;
            }
            return Ok(val);
        }
    }
    parse_tar_octal(field)
}

fn validate_tar_checksum(header: &[u8; 512]) -> Result<(), std::io::Error> {
    let expected = parse_tar_octal(&header[148..156])?;
    let mut unsigned_sum: u64 = 0;
    let mut signed_sum: i64 = 0;
    for (idx, &b) in header.iter().enumerate() {
        let eff = if (148..156).contains(&idx) { b' ' } else { b };
        unsigned_sum += eff as u64;
        signed_sum += (eff as i8) as i64;
    }
    if unsigned_sum == expected || signed_sum == expected as i64 {
        Ok(())
    } else {
        Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "Header arsip tar korup (checksum tidak valid)",
        ))
    }
}

fn skip_tar_bytes<R: Read>(reader: &mut R, mut remaining: u64) -> std::io::Result<()> {
    let mut discard = [0u8; 8192];
    while remaining > 0 {
        let want = remaining.min(discard.len() as u64) as usize;
        let n = reader.read(&mut discard[..want])?;
        if n == 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::UnexpectedEof,
                "Arsip tar terpotong saat membaca isi file",
            ));
        }
        remaining -= n as u64;
    }
    Ok(())
}

fn read_tar_metadata_string<R: Read>(
    reader: &mut R,
    size: u64,
    padding: u64,
) -> std::io::Result<String> {
    const MAX_META_LEN: u64 = 64 * 1024;
    if size > MAX_META_LEN {
        skip_tar_bytes(reader, size.saturating_add(padding))?;
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "Metadata nama file di dalam arsip tar terlalu panjang",
        ));
    }
    let mut buf = vec![0u8; size as usize];
    let mut filled = 0;
    while filled < buf.len() {
        let n = reader.read(&mut buf[filled..])?;
        if n == 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::UnexpectedEof,
                "Arsip tar terpotong saat membaca metadata nama file",
            ));
        }
        filled += n;
    }
    skip_tar_bytes(reader, padding)?;
    while buf.last() == Some(&0) {
        buf.pop();
    }
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

fn parse_pax_path(pax_data: &str) -> Option<String> {
    let mut rest = pax_data.as_bytes();
    while !rest.is_empty() {
        let sp = rest.iter().position(|&b| b == b' ')?;
        let len_str = std::str::from_utf8(&rest[..sp]).ok()?;
        let rec_len: usize = len_str.parse().ok()?;
        if rec_len == 0 || rec_len > rest.len() {
            return None;
        }
        let rec = &rest[sp + 1..rec_len];
        let rec = rec.strip_suffix(b"\n").unwrap_or(rec);
        if let Some(val) = rec.strip_prefix(b"path=") {
            return Some(String::from_utf8_lossy(val).into_owned());
        }
        rest = &rest[rec_len..];
    }
    None
}

fn extract_tar_cstr(field: &[u8]) -> String {
    let end = field.iter().position(|&b| b == 0).unwrap_or(field.len());
    String::from_utf8_lossy(&field[..end]).into_owned()
}

/// Streaming reader that exposes `.sql` entries inside a tar stream as a single SQL byte stream.
struct TarSqlReader<R: Read> {
    inner: R,
    entry_remaining: u64,
    entry_padding: u64,
    pending_sep: bool,
    emitted_any_sql: bool,
    last_byte: u8,
    done: bool,
    pending_long_name: Option<String>,
    pending_pax_path: Option<String>,
}

impl<R: Read> TarSqlReader<R> {
    fn new(inner: R) -> Self {
        Self {
            inner,
            entry_remaining: 0,
            entry_padding: 0,
            pending_sep: false,
            emitted_any_sql: false,
            last_byte: b'\n',
            done: false,
            pending_long_name: None,
            pending_pax_path: None,
        }
    }

    fn advance_to_next_sql_entry(&mut self) -> std::io::Result<bool> {
        let mut header = [0u8; 512];
        loop {
            if !read_exact_or_eof(&mut self.inner, &mut header)? {
                self.done = true;
                return Ok(false);
            }
            if header.iter().all(|&b| b == 0) {
                self.done = true;
                return Ok(false);
            }
            validate_tar_checksum(&header)?;
            let size = parse_tar_size(&header[124..136])?;
            let padding = (512 - (size % 512)) % 512;
            let typeflag = header[156];

            match typeflag {
                b'L' => {
                    let name = read_tar_metadata_string(&mut self.inner, size, padding)?;
                    self.pending_long_name = Some(name);
                    continue;
                }
                b'x' => {
                    let raw = read_tar_metadata_string(&mut self.inner, size, padding)?;
                    if let Some(p) = parse_pax_path(&raw) {
                        self.pending_pax_path = Some(p);
                    }
                    continue;
                }
                b'K' | b'g' => {
                    skip_tar_bytes(&mut self.inner, size.saturating_add(padding))?;
                    continue;
                }
                b'0' | 0 => {
                    let name = if let Some(p) = self.pending_pax_path.take() {
                        self.pending_long_name = None;
                        p
                    } else if let Some(l) = self.pending_long_name.take() {
                        l
                    } else {
                        let base = extract_tar_cstr(&header[0..100]);
                        let is_ustar = &header[257..262] == b"ustar";
                        let prefix = if is_ustar {
                            extract_tar_cstr(&header[345..500])
                        } else {
                            String::new()
                        };
                        if prefix.is_empty() {
                            base
                        } else {
                            format!("{}/{}", prefix, base)
                        }
                    };

                    let file_name = name.rsplit('/').next().unwrap_or(&name);
                    let is_apple_double = file_name.starts_with("._");
                    let is_sql = !is_apple_double
                        && file_name.to_ascii_lowercase().ends_with(".sql");

                    if !is_sql || size == 0 {
                        if is_sql {
                            self.emitted_any_sql = true;
                        }
                        skip_tar_bytes(&mut self.inner, size.saturating_add(padding))?;
                        continue;
                    }

                    if self.emitted_any_sql && self.last_byte != b'\n' {
                        self.pending_sep = true;
                    }
                    self.emitted_any_sql = true;
                    self.entry_remaining = size;
                    self.entry_padding = padding;
                    return Ok(true);
                }
                _ => {
                    self.pending_long_name = None;
                    self.pending_pax_path = None;
                    skip_tar_bytes(&mut self.inner, size.saturating_add(padding))?;
                }
            }
        }
    }
}

impl<R: Read> Read for TarSqlReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if buf.is_empty() || self.done {
            return Ok(0);
        }

        loop {
            if self.pending_sep {
                buf[0] = b'\n';
                self.pending_sep = false;
                self.last_byte = b'\n';
                return Ok(1);
            }

            if self.entry_remaining == 0 {
                if self.entry_padding > 0 {
                    let pad = self.entry_padding;
                    self.entry_padding = 0;
                    skip_tar_bytes(&mut self.inner, pad)?;
                }
                if !self.advance_to_next_sql_entry()? {
                    if !self.emitted_any_sql {
                        return Err(std::io::Error::new(
                            std::io::ErrorKind::InvalidData,
                            "Arsip .tar.gz tidak berisi file .sql",
                        ));
                    }
                    return Ok(0);
                }
                continue;
            }

            let want = self.entry_remaining.min(buf.len() as u64) as usize;
            let n = self.inner.read(&mut buf[..want])?;
            if n == 0 {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::UnexpectedEof,
                    "Arsip tar terpotong sebelum akhir file SQL",
                ));
            }
            self.entry_remaining -= n as u64;
            self.last_byte = buf[n - 1];
            return Ok(n);
        }
    }
}

fn open_reader(
    path: &str,
    pos: Arc<AtomicU64>,
) -> Result<(Box<dyn BufRead + Send>, bool), String> {
    let mut f = std::fs::File::open(path).map_err(|e| format!("Gagal membuka file: {}", e))?;
    let mut magic = [0u8; 2];
    let n = f.read(&mut magic).unwrap_or(0);
    f.seek(SeekFrom::Start(0))
        .map_err(|e| format!("Gagal membaca file: {}", e))?;
    let is_gzip = n == 2 && magic == [0x1f, 0x8b];
    let is_tar_gz = is_tar_gz_path(path);
    if is_tar_gz && !is_gzip {
        return Err("File arsip .tar.gz/.tgz bukan format gzip yang valid".to_string());
    }
    let counted = CountingRead { inner: f, pos };
    if is_gzip {
        let gz = flate2::read::MultiGzDecoder::new(BufReader::with_capacity(
            READ_BUF_BYTES,
            counted,
        ));
        if is_tar_gz {
            let tar_sql = TarSqlReader::new(gz);
            Ok((
                Box::new(BufReader::with_capacity(READ_BUF_BYTES, tar_sql)),
                true,
            ))
        } else {
            Ok((Box::new(BufReader::with_capacity(READ_BUF_BYTES, gz)), true))
        }
    } else {
        Ok((Box::new(BufReader::with_capacity(READ_BUF_BYTES, counted)), false))
    }
}

fn spawn_reader(
    path: String,
    start_offset: u64,
    dialect: Dialect,
    pos: Arc<AtomicU64>,
) -> Result<mpsc::Receiver<ReaderMsg>, String> {
    // open synchronously so "file not found" surfaces immediately
    let (mut reader, is_gzip) = open_reader(&path, pos.clone())?;
    let (tx, rx) = mpsc::channel::<ReaderMsg>(CHANNEL_STATEMENTS);
    std::thread::spawn(move || {
        if start_offset > 0 {
            let mut skipped = 0u64;
            if !is_gzip {
                if let Ok(mut f) = std::fs::File::open(&path) {
                    if f.seek(SeekFrom::Start(start_offset)).is_ok() {
                        pos.store(start_offset, Ordering::Relaxed);
                        let counted = CountingRead { inner: f, pos: pos.clone() };
                        reader = Box::new(BufReader::with_capacity(READ_BUF_BYTES, counted));
                        skipped = start_offset;
                    }
                }
            }
            while skipped < start_offset {
                let avail = match reader.fill_buf() {
                    Ok(b) => b.len(),
                    Err(e) => {
                        let _ = tx.blocking_send(ReaderMsg::Err(format!("Gagal membaca file: {}", e)));
                        return;
                    }
                };
                if avail == 0 {
                    break;
                }
                let take = (avail as u64).min(start_offset - skipped) as usize;
                reader.consume(take);
                skipped += take as u64;
            }
        }
        let tx2 = tx.clone();
        let res = split_stream(reader, start_offset, dialect, move |sql, end_offset| {
            tx2.blocking_send(ReaderMsg::Stmt(Stmt { sql, end_offset }))
                .is_ok()
        });
        match res {
            Ok(()) => {
                let _ = tx.blocking_send(ReaderMsg::Eof);
            }
            Err(e) => {
                let _ = tx.blocking_send(ReaderMsg::Err(e));
            }
        }
    });
    Ok(rx)
}

// ---------------------------------------------------------------------------
// Connection abstraction
// ---------------------------------------------------------------------------

enum Conn {
    My(sqlx::MySqlConnection),
    Pg(sqlx::PgConnection),
    Lite(sqlx::SqliteConnection),
}

impl Conn {
    fn exec<'a>(
        &'a mut self,
        sql: &'a str,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<u64, sqlx::Error>> + Send + 'a>> {
        match self {
            Conn::My(c) => Box::pin(async move {
                c.execute(sqlx::raw_sql(sql)).await.map(|r| r.rows_affected())
            }),
            Conn::Pg(c) => Box::pin(async move {
                c.execute(sqlx::raw_sql(sql)).await.map(|r| r.rows_affected())
            }),
            Conn::Lite(c) => Box::pin(async move {
                c.execute(sqlx::raw_sql(sql)).await.map(|r| r.rows_affected())
            }),
        }
    }
}

fn dialect_of(engine: &str) -> Result<Dialect, String> {
    match engine.to_lowercase().as_str() {
        "mysql" | "mariadb" => Ok(Dialect::MySql),
        "postgres" | "postgresql" => Ok(Dialect::Postgres),
        "sqlite" => Ok(Dialect::Sqlite),
        other => Err(format!("Import SQL belum didukung untuk engine '{}'", other)),
    }
}

async fn connect(cfg: &DbConnectionConfig, selected_db: &Option<String>) -> Result<Conn, String> {
    let mut cfg = cfg.clone();
    if let Some(db) = selected_db {
        if !db.trim().is_empty() {
            cfg.database = Some(db.clone());
        }
    }
    if let Some(db) = &cfg.database {
        if db.trim().is_empty() {
            cfg.database = None;
        }
    }
    let dialect = dialect_of(&cfg.engine)?;
    let fut = async {
        match dialect {
            Dialect::MySql => {
                // Keep sqlx's default +00:00 UTC session timezone so imports match
                // dbms_dump/mysqldump preambles (/*!40103 SET TIME_ZONE='+00:00' */)
                // and stay consistent across parallel workers and reconnects/resumes.
                let url = DbmsManager::build_mysql_url(&cfg);
                sqlx::MySqlConnection::connect(&url)
                    .await
                    .map(Conn::My)
                    .map_err(|e| format!("MySQL connection error: {}", e))
            }
            Dialect::Postgres => {
                let url = DbmsManager::build_pg_url(&cfg);
                sqlx::PgConnection::connect(&url)
                    .await
                    .map(Conn::Pg)
                    .map_err(|e| format!("PostgreSQL connection error: {}", e))
            }
            Dialect::Sqlite => {
                let path = cfg
                    .sqlite_path
                    .as_deref()
                    .ok_or_else(|| "Path SQLite belum ditentukan".to_string())?;
                let url = format!("sqlite://{}", path);
                sqlx::SqliteConnection::connect(&url)
                    .await
                    .map(Conn::Lite)
                    .map_err(|e| format!("SQLite connection error: {}", e))
            }
        }
    };
    match tokio::time::timeout(CONNECT_TIMEOUT, fut).await {
        Ok(r) => r,
        Err(_) => Err("Koneksi database timeout".to_string()),
    }
}

fn is_conn_error(e: &sqlx::Error) -> bool {
    match e {
        sqlx::Error::Io(_)
        | sqlx::Error::Tls(_)
        | sqlx::Error::Protocol(_)
        | sqlx::Error::PoolClosed
        | sqlx::Error::PoolTimedOut
        | sqlx::Error::WorkerCrashed => true,
        sqlx::Error::Database(d) => d
            .code()
            .map(|c| {
                let c = c.as_ref();
                c.starts_with("08") || c.starts_with("57P0") || c == "2006" || c == "2013"
            })
            .unwrap_or(false),
        _ => false,
    }
}

// ---------------------------------------------------------------------------
// Statement classification
// ---------------------------------------------------------------------------

fn first_keyword(sql: &str) -> String {
    let mut rest = sql.trim_start();
    loop {
        if rest.starts_with("--") || rest.starts_with('#') {
            match rest.find('\n') {
                Some(i) => rest = rest[i + 1..].trim_start(),
                None => return String::new(),
            }
        } else if rest.starts_with("/*") {
            // Unwrap MySQL executable comments /*!NNNNN ... */ so directives like
            // SET TIME_ZONE / SET NAMES / SET SQL_MODE / SET FOREIGN_KEY_CHECKS
            // are recognized and broadcast to all parallel workers.
            if rest.starts_with("/*!") {
                let after = &rest[3..];
                let digit_len = after.bytes().take_while(|b| b.is_ascii_digit()).count();
                let inner = after[digit_len..].trim_start();
                if let Some(kw) = inner
                    .split(|c: char| !c.is_ascii_alphabetic())
                    .next()
                    .filter(|s| !s.is_empty())
                {
                    return kw.to_ascii_uppercase();
                }
            }
            match rest.find("*/") {
                Some(i) => rest = rest[i + 2..].trim_start(),
                None => return String::new(),
            }
        } else {
            break;
        }
    }
    rest.split(|c: char| !c.is_ascii_alphabetic())
        .next()
        .unwrap_or("")
        .to_ascii_uppercase()
}

fn is_insert_like(sql: &str) -> bool {
    matches!(first_keyword(sql).as_str(), "INSERT" | "REPLACE")
}

fn is_tx_control(kw: &str) -> bool {
    matches!(kw, "BEGIN" | "START" | "COMMIT" | "ROLLBACK" | "END")
}

fn is_ddl(kw: &str) -> bool {
    matches!(
        kw,
        "CREATE"
            | "DROP"
            | "ALTER"
            | "TRUNCATE"
            | "RENAME"
            | "LOCK"
            | "UNLOCK"
            | "VACUUM"
            | "PRAGMA"
    )
}

fn is_mysql_tx_rollback_err(dialect: Dialect, err: &sqlx::Error) -> bool {
    if dialect != Dialect::MySql {
        return false;
    }
    if let sqlx::Error::Database(db) = err {
        if let Some(code) = db.code() {
            return matches!(code.as_ref(), "40001" | "1213" | "1205");
        }
    }
    let msg = err.to_string().to_ascii_lowercase();
    msg.contains("deadlock found") || msg.contains("lock wait timeout")
}

fn preview(sql: &str) -> String {
    let one: String = sql.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() > 160 {
        format!("{}...", one.chars().take(160).collect::<String>())
    } else {
        one
    }
}

// ---------------------------------------------------------------------------
// Progress
// ---------------------------------------------------------------------------

struct RateState {
    at: Instant,
    rows: u64,
    ema: f64,
}

struct Progress {
    import_id: String,
    started: Instant,
    total_bytes: u64,
    file_pos: Arc<AtomicU64>,
    stmts: AtomicU64,
    rows: AtomicU64,
    failed: AtomicU64,
    attempt: AtomicU32,
    committed_off: AtomicU64,
    committed_snap: Mutex<Snapshot>,
    cb: ImportCallback,
    error_log: String,
    last_emit: Mutex<Instant>,
    rate: Mutex<RateState>,
}

#[derive(Clone, Copy, Default)]
struct Snapshot {
    stmts: u64,
    rows: u64,
    failed: u64,
}

impl Progress {
    fn snapshot(&self) -> Snapshot {
        Snapshot {
            stmts: self.stmts.load(Ordering::Relaxed),
            rows: self.rows.load(Ordering::Relaxed),
            failed: self.failed.load(Ordering::Relaxed),
        }
    }

    fn restore(&self, s: Snapshot) {
        self.stmts.store(s.stmts, Ordering::Relaxed);
        self.rows.store(s.rows, Ordering::Relaxed);
        self.failed.store(s.failed, Ordering::Relaxed);
    }

    fn mark_committed(&self, offset: u64, snap: Snapshot) {
        self.committed_off.store(offset, Ordering::Relaxed);
        *self.committed_snap.lock() = snap;
    }

    fn committed_offset(&self) -> u64 {
        self.committed_off.load(Ordering::Relaxed)
    }

    fn committed_snapshot(&self) -> Snapshot {
        *self.committed_snap.lock()
    }

    fn build(
        &self,
        status: &str,
        message: String,
        resume_offset: u64,
        can_resume: bool,
        cur_secs: u64,
    ) -> DbImportProgressEvent {
        let rows = self.rows.load(Ordering::Relaxed);
        let elapsed = self.started.elapsed();
        let rate = {
            let mut r = self.rate.lock();
            let dt = r.at.elapsed().as_secs_f64();
            if dt >= 1.0 {
                let inst = rows.saturating_sub(r.rows) as f64 / dt;
                r.ema = if r.ema == 0.0 { inst } else { r.ema * 0.6 + inst * 0.4 };
                r.at = Instant::now();
                r.rows = rows;
            }
            r.ema as u64
        };
        let pos = self.file_pos.load(Ordering::Relaxed);
        let percent = if status == "completed" {
            100
        } else if self.total_bytes > 0 {
            ((pos as f64 / self.total_bytes as f64) * 100.0).min(99.0) as u8
        } else {
            0
        };
        DbImportProgressEvent {
            import_id: self.import_id.clone(),
            status: status.to_string(),
            bytes_read: pos.min(self.total_bytes.max(pos)),
            total_bytes: self.total_bytes,
            statements_done: self.stmts.load(Ordering::Relaxed),
            statements_failed: self.failed.load(Ordering::Relaxed),
            rows_affected: rows,
            elapsed_ms: elapsed.as_millis() as u64,
            rows_per_sec: rate,
            percent,
            resume_offset,
            can_resume,
            retry_attempt: self.attempt.load(Ordering::Relaxed),
            max_retries: MAX_RECONNECTS,
            current_statement_secs: cur_secs,
            message,
            error_log_path: self.error_log.clone(),
        }
    }

    fn emit_final(&self, status: &str, message: String, resume_offset: u64, can_resume: bool) {
        (self.cb)(self.build(status, message, resume_offset, can_resume, 0));
    }

    fn emit_tick(&self, committed_off: u64, cur_secs: u64, force: bool) {
        {
            let mut last = self.last_emit.lock();
            if !force && last.elapsed() < EMIT_INTERVAL {
                return;
            }
            *last = Instant::now();
        }
        let msg = if cur_secs >= 10 {
            format!("Statement sedang berjalan {} detik...", cur_secs)
        } else {
            String::new()
        };
        (self.cb)(self.build("running", msg, committed_off, true, cur_secs));
    }
}

// ---------------------------------------------------------------------------
// Execution
// ---------------------------------------------------------------------------

enum Guarded {
    Ok(u64),
    Err(sqlx::Error),
    Stopped,
    TimedOut,
}

async fn exec_guarded(
    conn: &mut Conn,
    sql: &str,
    stop: &AtomicU8,
    prog: &Progress,
    committed_off: u64,
) -> Guarded {
    let started = Instant::now();
    let fut = conn.exec(sql);
    tokio::pin!(fut);
    loop {
        tokio::select! {
            r = &mut fut => {
                return match r {
                    Ok(n) => Guarded::Ok(n),
                    Err(e) => Guarded::Err(e),
                };
            }
            _ = tokio::time::sleep(STOP_POLL) => {
                if stop.load(Ordering::SeqCst) != STOP_NONE {
                    return Guarded::Stopped;
                }
                if started.elapsed() >= STATEMENT_TIMEOUT {
                    return Guarded::TimedOut;
                }
                prog.emit_tick(committed_off, started.elapsed().as_secs(), false);
            }
        }
    }
}

enum Outcome {
    Completed,
    Stopped { cancel: bool, offset: u64 },
    SqlError { msg: String, offset: u64 },
    ConnError { msg: String, offset: u64 },
    Fatal { msg: String, offset: u64 },
}

struct Tx {
    open: bool,
    stmts: u64,
    batches: u64,
    bytes: usize,
    last_end: u64,
}

struct Exec<'a> {
    conn: Conn,
    dialect: Dialect,
    stop: &'a AtomicU8,
    prog: &'a Progress,
    skip_errors: bool,
    tx: Tx,
    commit_every_stmts: u64,
    commit_every_bytes: usize,
    commit_every_batches: u64,
    batch_max_bytes: usize,
    committed_off: u64,
    committed_snap: Snapshot,
    error_log_lines: u64,
    error_log_path: String,
}

fn is_mysql_restore_old_var_null_msg(dialect: Dialect, sql: &str, err_msg: &str) -> bool {
    if dialect != Dialect::MySql {
        return false;
    }
    let upper = sql.to_ascii_uppercase();
    if !upper.contains("@OLD_") || !upper.contains("SET ") {
        return false;
    }
    let err_lower = err_msg.to_ascii_lowercase();
    err_lower.contains("can't be set to the value of 'null'")
        && (err_lower.contains("1231") || err_lower.contains("variable '"))
}

fn is_mysql_restore_old_var_null_err(dialect: Dialect, sql: &str, err: &sqlx::Error) -> bool {
    is_mysql_restore_old_var_null_msg(dialect, sql, &err.to_string())
}

impl<'a> Exec<'a> {
    /// Runs one SQL string with stop / timeout guards. Err(Outcome) aborts the attempt.
    async fn run(&mut self, sql: &str) -> Result<Result<u64, sqlx::Error>, Outcome> {
        match exec_guarded(&mut self.conn, sql, self.stop, self.prog, self.committed_off).await {
            Guarded::Ok(n) => Ok(Ok(n)),
            Guarded::Err(e) => {
                if is_conn_error(&e) {
                    Err(Outcome::ConnError {
                        msg: e.to_string(),
                        offset: self.committed_off,
                    })
                } else {
                    Ok(Err(e))
                }
            }
            Guarded::Stopped => Err(Outcome::Stopped {
                cancel: self.stop.load(Ordering::SeqCst) == STOP_CANCEL,
                offset: self.committed_off,
            }),
            Guarded::TimedOut => Err(Outcome::ConnError {
                msg: format!("Statement tidak merespons selama {} menit", STATEMENT_TIMEOUT.as_secs() / 60),
                offset: self.committed_off,
            }),
        }
    }

    async fn begin(&mut self) -> Result<(), Outcome> {
        if self.tx.open {
            return Ok(());
        }
        match self.run("BEGIN").await? {
            Ok(_) => {
                self.tx = Tx {
                    open: true,
                    stmts: 0,
                    batches: 0,
                    bytes: 0,
                    last_end: self.committed_off,
                };
                Ok(())
            }
            Err(e) => Err(Outcome::SqlError {
                msg: format!("BEGIN gagal: {}", e),
                offset: self.committed_off,
            }),
        }
    }

    async fn commit(&mut self) -> Result<(), Outcome> {
        if !self.tx.open {
            return Ok(());
        }
        match self.run("COMMIT").await? {
            Ok(_) => {
                self.tx.open = false;
                self.committed_off = self.tx.last_end;
                self.committed_snap = self.prog.snapshot();
                self.prog.mark_committed(self.committed_off, self.committed_snap);
                self.tx.stmts = 0;
                self.tx.batches = 0;
                self.tx.bytes = 0;
                Ok(())
            }
            Err(e) => Err(Outcome::SqlError {
                msg: format!("COMMIT gagal: {}", e),
                offset: self.committed_off,
            }),
        }
    }

    async fn rollback_quiet(&mut self) {
        if self.tx.open {
            let _ = tokio::time::timeout(Duration::from_secs(10), self.conn.exec("ROLLBACK")).await;
            self.tx.open = false;
            self.tx.stmts = 0;
            self.tx.batches = 0;
            self.tx.bytes = 0;
        }
    }

    async fn try_savepoint(&mut self, name: &str) -> Result<bool, Outcome> {
        match self.run(&format!("SAVEPOINT {}", name)).await? {
            Ok(_) => Ok(true),
            Err(e) => {
                if self.dialect == Dialect::Postgres {
                    self.rollback_quiet().await;
                    Err(Outcome::SqlError {
                        msg: format!("SAVEPOINT {} gagal: {}", name, e),
                        offset: self.committed_off,
                    })
                } else {
                    let is_deadlock_or_abort = e
                        .as_database_error()
                        .and_then(|d| d.code())
                        .map(|c| c == "1213" || c == "1205")
                        .unwrap_or(false);
                    if is_deadlock_or_abort {
                        self.rollback_quiet().await;
                        Err(Outcome::SqlError {
                            msg: format!("Transaksi dibatalkan database saat SAVEPOINT {}: {}", name, e),
                            offset: self.committed_off,
                        })
                    } else {
                        Ok(false)
                    }
                }
            }
        }
    }

    async fn release_savepoint(&mut self, name: &str) -> Result<(), Outcome> {
        match self.run(&format!("RELEASE SAVEPOINT {}", name)).await? {
            Ok(_) => Ok(()),
            Err(e) => {
                self.rollback_quiet().await;
                Err(Outcome::SqlError {
                    msg: format!("RELEASE SAVEPOINT {} gagal: {}", name, e),
                    offset: self.committed_off,
                })
            }
        }
    }

    async fn rollback_to_savepoint(&mut self, name: &str) -> Result<(), Outcome> {
        if let Err(e) = self.run(&format!("ROLLBACK TO SAVEPOINT {}", name)).await? {
            self.rollback_quiet().await;
            return Err(Outcome::SqlError {
                msg: format!("ROLLBACK TO SAVEPOINT {} gagal: {}", name, e),
                offset: self.committed_off,
            });
        }
        if let Err(e) = self.run(&format!("RELEASE SAVEPOINT {}", name)).await? {
            self.rollback_quiet().await;
            return Err(Outcome::SqlError {
                msg: format!("RELEASE SAVEPOINT {} gagal: {}", name, e),
                offset: self.committed_off,
            });
        }
        Ok(())
    }

    fn log_skipped(&mut self, idx: u64, sql: &str, err: &str) {
        self.error_log_lines += 1;
        if self.error_log_lines > MAX_ERROR_LOG_LINES || self.error_log_path.is_empty() {
            return;
        }
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.error_log_path)
        {
            let _ = writeln!(f, "#{} | {} | {}", idx, err.replace('\n', " "), preview(sql));
        }
    }

    async fn exec_single(&mut self, st: &Stmt) -> Result<(), Outcome> {
        let kw = first_keyword(&st.sql);
        if is_tx_control(&kw) {
            // we manage transactions ourselves
            self.tx.last_end = st.end_offset;
            if !self.tx.open {
                self.committed_off = st.end_offset;
            }
            return Ok(());
        }
        let ddl = is_ddl(&kw);
        let autocommit_mode = ddl;
        if autocommit_mode {
            self.commit().await?;
        } else {
            self.begin().await?;
        }
        let use_sp = !autocommit_mode && self.skip_errors && self.dialect == Dialect::Postgres;
        let sp_ok = if use_sp {
            self.try_savepoint("boba_sp").await?
        } else {
            false
        };
        match self.run(&st.sql).await? {
            Ok(n) => {
                if sp_ok {
                    self.release_savepoint("boba_sp").await?;
                }
                self.prog.rows.fetch_add(n, Ordering::Relaxed);
                self.prog.stmts.fetch_add(1, Ordering::Relaxed);
            }
            Err(e) => {
                if is_mysql_restore_old_var_null_err(self.dialect, &st.sql, &e) {
                    if sp_ok {
                        self.release_savepoint("boba_sp").await?;
                    }
                    self.prog.stmts.fetch_add(1, Ordering::Relaxed);
                } else {
                    let idx = self.prog.stmts.load(Ordering::Relaxed)
                        + self.prog.failed.load(Ordering::Relaxed)
                        + 1;
                    if self.skip_errors {
                        if is_mysql_tx_rollback_err(self.dialect, &e) {
                            self.rollback_quiet().await;
                            return Err(Outcome::ConnError {
                                msg: format!(
                                    "MySQL rollback otomatis (deadlock/lock timeout) pada statement #{}: {} | {}",
                                    idx,
                                    e,
                                    preview(&st.sql)
                                ),
                                offset: self.committed_off,
                            });
                        }
                        if sp_ok {
                            self.rollback_to_savepoint("boba_sp").await?;
                        }
                        self.prog.failed.fetch_add(1, Ordering::Relaxed);
                        self.log_skipped(idx, &st.sql, &e.to_string());
                    } else {
                        let msg = format!(
                            "Statement #{} gagal: {} | {}",
                            idx,
                            e,
                            preview(&st.sql)
                        );
                        self.rollback_quiet().await;
                        return Err(Outcome::SqlError { msg, offset: self.committed_off });
                    }
                }
            }
        }
        self.tx.last_end = st.end_offset;
        if autocommit_mode {
            self.committed_off = st.end_offset;
            self.committed_snap = self.prog.snapshot();
            self.prog.mark_committed(self.committed_off, self.committed_snap);
        } else {
            self.tx.stmts += 1;
            self.tx.bytes += st.sql.len();
            if self.tx.stmts >= self.commit_every_stmts || self.tx.bytes >= self.commit_every_bytes {
                self.commit().await?;
            }
        }
        Ok(())
    }

    async fn exec_batch(&mut self, batch: &[Stmt]) -> Result<(), Outcome> {
        let joined_len: usize = batch.iter().map(|s| s.sql.len() + 2).sum();
        let mut joined = String::with_capacity(joined_len);
        for s in batch {
            joined.push_str(&s.sql);
            joined.push_str(";\n");
        }
        self.begin().await?;
        let sp_ok = if self.skip_errors {
            self.try_savepoint("boba_batch").await?
        } else {
            false
        };
        if self.skip_errors && !sp_ok {
            self.commit().await?;
            self.begin().await?;
        }
        match self.run(&joined).await? {
            Ok(n) => {
                if sp_ok {
                    self.release_savepoint("boba_batch").await?;
                }
                self.prog.rows.fetch_add(n, Ordering::Relaxed);
                self.prog.stmts.fetch_add(batch.len() as u64, Ordering::Relaxed);
                self.tx.stmts += batch.len() as u64;
                self.tx.bytes += joined.len();
                self.tx.last_end = batch.last().map(|s| s.end_offset).unwrap_or(self.committed_off);
                if self.tx.stmts >= self.commit_every_stmts || self.tx.bytes >= self.commit_every_bytes {
                    self.commit().await?;
                }
                Ok(())
            }
            Err(e) => {
                if !self.skip_errors {
                    let first_idx = self.prog.stmts.load(Ordering::Relaxed)
                        + self.prog.failed.load(Ordering::Relaxed)
                        + 1;
                    let first_sql = batch.first().map(|s| s.sql.as_str()).unwrap_or("");
                    let msg = format!(
                        "Batch mulai statement #{} ({} statement) gagal: {} | {}",
                        first_idx,
                        batch.len(),
                        e,
                        preview(first_sql)
                    );
                    self.rollback_quiet().await;
                    return Err(Outcome::SqlError { msg, offset: self.committed_off });
                }
                // Roll back only this batch, then replay one by one to isolate offending statements.
                if sp_ok {
                    self.rollback_to_savepoint("boba_batch").await?;
                } else {
                    self.rollback_quiet().await;
                }
                for s in batch {
                    self.exec_single(s).await?;
                }
                Ok(())
            }
        }
    }

    async fn exec_pg_copy_chunk(&mut self, copy_sql: &str, data: &[u8]) -> Result<Result<u64, sqlx::Error>, Outcome> {
        let pg = match &mut self.conn {
            Conn::Pg(c) => c,
            _ => {
                return Err(Outcome::Fatal {
                    msg: "COPY FROM STDIN hanya tersedia untuk PostgreSQL".to_string(),
                    offset: self.committed_off,
                });
            }
        };
        let started = Instant::now();
        let copy_in_fut = pg.copy_in_raw(copy_sql);
        tokio::pin!(copy_in_fut);
        let mut copy = loop {
            let sig = self.stop.load(Ordering::SeqCst);
            if sig != STOP_NONE {
                return Err(Outcome::Stopped {
                    cancel: sig == STOP_CANCEL,
                    offset: self.committed_off,
                });
            }
            if started.elapsed() >= STATEMENT_TIMEOUT {
                return Err(Outcome::ConnError {
                    msg: format!("COPY tidak merespons selama {} menit", STATEMENT_TIMEOUT.as_secs() / 60),
                    offset: self.committed_off,
                });
            }
            match tokio::time::timeout(STOP_POLL, &mut copy_in_fut).await {
                Ok(Ok(c)) => break c,
                Ok(Err(e)) => {
                    return if is_conn_error(&e) {
                        Err(Outcome::ConnError {
                            msg: e.to_string(),
                            offset: self.committed_off,
                        })
                    } else {
                        Ok(Err(e))
                    };
                }
                Err(_) => continue,
            }
        };

        for slice in data.chunks(PG_COPY_SEND_SLICE_BYTES) {
            let elapsed = started.elapsed();
            if elapsed >= STATEMENT_TIMEOUT {
                let _ = copy.abort("statement timeout").await;
                return Err(Outcome::ConnError {
                    msg: format!("COPY tidak merespons selama {} menit", STATEMENT_TIMEOUT.as_secs() / 60),
                    offset: self.committed_off,
                });
            }
            self.prog.emit_tick(self.committed_off, elapsed.as_secs(), false);
            let send_outcome = {
                let send_fut = copy.send(slice);
                tokio::pin!(send_fut);
                loop {
                    let sig = self.stop.load(Ordering::SeqCst);
                    if sig != STOP_NONE {
                        break Err(Outcome::Stopped {
                            cancel: sig == STOP_CANCEL,
                            offset: self.committed_off,
                        });
                    }
                    if started.elapsed() >= STATEMENT_TIMEOUT {
                        break Err(Outcome::ConnError {
                            msg: "COPY timeout saat mengirim data".to_string(),
                            offset: self.committed_off,
                        });
                    }
                    match tokio::time::timeout(STOP_POLL, &mut send_fut).await {
                        Ok(Ok(_)) => break Ok(Ok(())),
                        Ok(Err(e)) => break Ok(Err(e)),
                        Err(_) => continue,
                    }
                }
            };
            match send_outcome {
                Ok(Ok(())) => {}
                Ok(Err(e)) => {
                    let _ = copy.abort("send failed").await;
                    return if is_conn_error(&e) {
                        Err(Outcome::ConnError {
                            msg: e.to_string(),
                            offset: self.committed_off,
                        })
                    } else {
                        Ok(Err(e))
                    };
                }
                Err(o) => {
                    let _ = copy.abort("stopped or timeout").await;
                    return Err(o);
                }
            }
        }

        let finish_fut = copy.finish();
        tokio::pin!(finish_fut);
        loop {
            let sig = self.stop.load(Ordering::SeqCst);
            if sig != STOP_NONE {
                return Err(Outcome::Stopped {
                    cancel: sig == STOP_CANCEL,
                    offset: self.committed_off,
                });
            }
            if started.elapsed() >= STATEMENT_TIMEOUT {
                return Err(Outcome::ConnError {
                    msg: "COPY finish timeout".to_string(),
                    offset: self.committed_off,
                });
            }
            match tokio::time::timeout(STOP_POLL, &mut finish_fut).await {
                Ok(Ok(n)) => return Ok(Ok(n)),
                Ok(Err(e)) => {
                    return if is_conn_error(&e) {
                        Err(Outcome::ConnError {
                            msg: e.to_string(),
                            offset: self.committed_off,
                        })
                    } else {
                        Ok(Err(e))
                    };
                }
                Err(_) => continue,
            }
        }
    }
}

async fn query_mysql_max_packet(conn: &mut Conn) -> Option<usize> {
    let c = match conn {
        Conn::My(c) => c,
        _ => return None,
    };
    let res = tokio::time::timeout(
        CONNECT_TIMEOUT,
        sqlx::query_scalar::<_, u64>("SELECT CAST(@@max_allowed_packet AS UNSIGNED)")
            .fetch_one(c),
    )
    .await;
    match res {
        Ok(Ok(v)) if v > 0 => Some(v.min(usize::MAX as u64) as usize),
        _ => None,
    }
}

fn effective_batch_max_bytes(base: usize, max_packet: Option<usize>, bulk_load: bool) -> usize {
    match max_packet {
        Some(mp) if mp > 0 => {
            // Leave headroom for MySQL packet framing and multi-statement wrapper.
            let safe = (mp.saturating_mul(3) / 4).min(MAX_DYNAMIC_BATCH_BYTES);
            let target = if bulk_load {
                safe
            } else {
                safe.min(base)
            };
            target.max(16 * 1024)
        }
        _ => base,
    }
}

async fn attempt_once(
    resolver: &ConfigResolver,
    req: &DbImportRequest,
    stop: &AtomicU8,
    prog: &Progress,
    dialect_hint: Option<Dialect>,
    resume: u64,
    force_reconnect: bool,
) -> Outcome {
    let cfg = match resolver(force_reconnect).await {
        Ok(c) => c,
        Err(e) => return Outcome::ConnError { msg: e, offset: resume },
    };
    let dialect = match dialect_hint.map(Ok).unwrap_or_else(|| dialect_of(&cfg.engine)) {
        Ok(d) => d,
        Err(e) => return Outcome::Fatal { msg: e, offset: resume },
    };
    if stop.load(Ordering::SeqCst) != STOP_NONE {
        return Outcome::Stopped {
            cancel: stop.load(Ordering::SeqCst) == STOP_CANCEL,
            offset: resume,
        };
    }
    let mut conn = match connect(&cfg, &req.selected_db).await {
        Ok(c) => c,
        Err(e) => return Outcome::ConnError { msg: e, offset: resume },
    };

    let is_csv = req.mode.as_deref() == Some("csv");
    let skip_errors = req.on_error.as_deref() == Some("skip");
    let bulk_load = req.bulk_load.unwrap_or(false);
    let use_pg_copy = is_csv && bulk_load && dialect == Dialect::Postgres;
    let requested_workers = req.parallel_workers.unwrap_or(1).clamp(1, 4) as usize;
    let use_parallel =
        requested_workers > 1 && bulk_load && dialect != Dialect::Sqlite && !use_pg_copy;

    let max_packet = if dialect == Dialect::MySql {
        query_mysql_max_packet(&mut conn).await
    } else {
        None
    };
    let sql_batch_max_bytes = effective_batch_max_bytes(BATCH_MAX_BYTES, max_packet, bulk_load);
    let csv_base_bytes = if bulk_load {
        CSV_BULK_BATCH_MAX_BYTES
    } else {
        CSV_BATCH_MAX_BYTES
    };
    let csv_batch_max_bytes = effective_batch_max_bytes(csv_base_bytes, max_packet, bulk_load);

    prog.file_pos.store(0, Ordering::Relaxed);
    let mut sql_rx = None;
    let mut csv_rx = None;
    let mut pg_copy_meta: Option<PgCopyMeta> = None;
    if is_csv {
        match spawn_csv_reader(
            req,
            resume,
            dialect,
            skip_errors,
            bulk_load,
            csv_batch_max_bytes,
            use_pg_copy,
            prog.file_pos.clone(),
        ) {
            Ok((r, meta)) => {
                csv_rx = Some(r);
                pg_copy_meta = meta;
            }
            Err(e) => return Outcome::Fatal { msg: e, offset: resume },
        }
    } else {
        match spawn_reader(req.file_path.clone(), resume, dialect, prog.file_pos.clone()) {
            Ok(r) => sql_rx = Some(r),
            Err(e) => return Outcome::Fatal { msg: e, offset: resume },
        }
    }

    let (commit_every_stmts, commit_every_bytes, commit_every_batches) = if bulk_load {
        (
            BULK_COMMIT_EVERY_STATEMENTS,
            BULK_COMMIT_EVERY_BYTES,
            BULK_CSV_COMMIT_EVERY_BATCHES,
        )
    } else {
        (
            COMMIT_EVERY_STATEMENTS,
            COMMIT_EVERY_BYTES,
            CSV_COMMIT_EVERY_BATCHES,
        )
    };

    let mut ex = Exec {
        conn,
        dialect,
        stop,
        prog,
        skip_errors,
        tx: Tx {
            open: false,
            stmts: 0,
            batches: 0,
            bytes: 0,
            last_end: resume,
        },
        commit_every_stmts,
        commit_every_bytes,
        commit_every_batches,
        batch_max_bytes: sql_batch_max_bytes,
        committed_off: resume,
        committed_snap: prog.committed_snapshot(),
        error_log_lines: 0,
        error_log_path: prog.error_log.clone(),
    };

    if req.disable_fk_checks {
        let init = match dialect {
            Dialect::MySql => "SET FOREIGN_KEY_CHECKS=0, UNIQUE_CHECKS=0",
            Dialect::Postgres => "SET session_replication_role = replica",
            Dialect::Sqlite => "PRAGMA foreign_keys = OFF",
        };
        match ex.run(init).await {
            Ok(_) => {}
            Err(o) => return o,
        }
    }

    if bulk_load && dialect == Dialect::Sqlite {
        for pragma in [
            "PRAGMA synchronous = NORMAL",
            "PRAGMA cache_size = -64000",
            "PRAGMA temp_store = MEMORY",
        ] {
            if let Err(o) = ex.run(pragma).await {
                return o;
            }
        }
    }

    if use_parallel {
        let mut extra_conns: Vec<Conn> = Vec::with_capacity(requested_workers - 1);
        for _ in 1..requested_workers {
            if stop.load(Ordering::SeqCst) != STOP_NONE {
                break;
            }
            match connect(&cfg, &req.selected_db).await {
                Ok(mut c) => {
                    if req.disable_fk_checks {
                        let init = match dialect {
                            Dialect::MySql => "SET FOREIGN_KEY_CHECKS=0, UNIQUE_CHECKS=0",
                            Dialect::Postgres => "SET session_replication_role = replica",
                            Dialect::Sqlite => "PRAGMA foreign_keys = OFF",
                        };
                        if tokio::time::timeout(CONNECT_TIMEOUT, c.exec(init))
                            .await
                            .ok()
                            .and_then(Result::ok)
                            .is_none()
                        {
                            break;
                        }
                    }
                    extra_conns.push(c);
                }
                Err(_) => {
                    // Server may have limited max_connections; proceed with workers we opened.
                    break;
                }
            }
        }
        if !extra_conns.is_empty() {
            let mut conns = Vec::with_capacity(1 + extra_conns.len());
            conns.push(ex.conn);
            conns.extend(extra_conns);
            let res = if let Some(mut rx) = csv_rx {
                drive_csv_parallel(
                    conns,
                    dialect,
                    stop,
                    prog,
                    skip_errors,
                    resume,
                    &mut rx,
                )
                .await
            } else if let Some(mut rx) = sql_rx {
                drive_sql_parallel(
                    conns,
                    dialect,
                    stop,
                    prog,
                    skip_errors,
                    resume,
                    sql_batch_max_bytes,
                    &mut rx,
                )
                .await
            } else {
                Err(Outcome::Fatal {
                    msg: "Reader import tidak tersedia".to_string(),
                    offset: resume,
                })
            };
            return match res {
                Ok(()) => Outcome::Completed,
                Err(o) => o,
            };
        }
    }

    let drive_res = if let Some(mut rx) = csv_rx {
        drive_csv(&mut ex, &mut rx, pg_copy_meta.as_ref()).await
    } else if let Some(mut rx) = sql_rx {
        drive(&mut ex, &mut rx).await
    } else {
        Err(Outcome::Fatal {
            msg: "Reader import tidak tersedia".to_string(),
            offset: resume,
        })
    };

    match drive_res {
        Ok(()) => Outcome::Completed,
        Err(o) => {
            ex.rollback_quiet().await;
            o
        }
    }
}

struct Watermark {
    next_seq: u64,
    next_commit_seq: u64,
    committed_off: u64,
    committed_snap: Snapshot,
    done: std::collections::BTreeMap<u64, (u64, Snapshot)>,
    in_flight_ranges: HashMap<u64, (u64, u64)>,
    confirmed_ranges: Vec<(u64, u64)>,
}

impl Watermark {
    fn new_with_snapshot(start_offset: u64, committed_snap: Snapshot) -> Self {
        Self {
            next_seq: 0,
            next_commit_seq: 0,
            committed_off: start_offset,
            committed_snap,
            done: std::collections::BTreeMap::new(),
            in_flight_ranges: HashMap::new(),
            confirmed_ranges: Vec::new(),
        }
    }

    fn alloc_seq(&mut self) -> u64 {
        let s = self.next_seq;
        self.next_seq += 1;
        s
    }

    fn track_in_flight(&mut self, seq: u64, start_offset: u64, end_offset: u64) {
        if end_offset > start_offset {
            self.in_flight_ranges.insert(seq, (start_offset, end_offset));
        }
    }

    fn snapshot_resume_hints(
        &self,
        prior_confirmed: &[(u64, u64)],
        prior_maybe: &[(u64, u64)],
    ) -> ImportResumeHints {
        let mut confirmed = Vec::with_capacity(self.confirmed_ranges.len() + prior_confirmed.len());
        confirmed.extend_from_slice(prior_confirmed);
        confirmed.extend_from_slice(&self.confirmed_ranges);
        merge_ranges(&mut confirmed, self.committed_off);

        let mut maybe = Vec::with_capacity(self.in_flight_ranges.len() + prior_maybe.len());
        maybe.extend_from_slice(prior_maybe);
        maybe.extend(self.in_flight_ranges.values().copied());
        merge_ranges(&mut maybe, self.committed_off);

        ImportResumeHints {
            confirmed_ranges: confirmed,
            maybe_committed_ranges: maybe,
        }
    }

    /// Marks `seq` as durably committed at `end_offset`. Returns `Some(new_offset)`
    /// when the contiguous committed watermark advances.
    #[allow(dead_code)]
    fn mark_done(&mut self, seq: u64, end_offset: u64) -> Option<u64> {
        self.mark_done_delta(seq, end_offset, Snapshot::default())
            .map(|(off, _)| off)
    }

    /// Marks `seq` as durably committed with its exact `(stmts, rows, failed)` deltas.
    /// Contiguous advancement ensures reconnect restores exact committed stats without double-counting.
    fn mark_done_delta(
        &mut self,
        seq: u64,
        end_offset: u64,
        delta: Snapshot,
    ) -> Option<(u64, Snapshot)> {
        if let Some(range) = self.in_flight_ranges.remove(&seq) {
            self.confirmed_ranges.push(range);
        }
        self.done.insert(seq, (end_offset, delta));
        let mut advanced = false;
        while let Some((off, d)) = self.done.remove(&self.next_commit_seq) {
            if off > self.committed_off {
                self.committed_off = off;
                advanced = true;
            }
            self.committed_snap.stmts += d.stmts;
            self.committed_snap.rows += d.rows;
            self.committed_snap.failed += d.failed;
            self.next_commit_seq += 1;
        }
        if advanced {
            self.confirmed_ranges.retain(|&(_, e)| e > self.committed_off);
            Some((self.committed_off, self.committed_snap))
        } else {
            None
        }
    }

    fn advance_barrier(&mut self, end_offset: u64) {
        self.done.clear();
        self.in_flight_ranges.clear();
        self.confirmed_ranges.clear();
        self.next_commit_seq = self.next_seq;
        if end_offset > self.committed_off {
            self.committed_off = end_offset;
        }
    }
}

struct SharedErrorLog {
    path: String,
    lines: u64,
    writer: Option<std::io::BufWriter<std::fs::File>>,
}

impl SharedErrorLog {
    fn new(path: String) -> Self {
        Self { path, lines: 0, writer: None }
    }

    fn write(&mut self, idx: u64, sql: &str, err: &str) {
        if self.lines >= MAX_ERROR_LOG_LINES || self.path.is_empty() {
            return;
        }
        self.lines += 1;
        if self.writer.is_none() {
            if let Ok(f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&self.path)
            {
                self.writer = Some(std::io::BufWriter::with_capacity(16 * 1024, f));
            }
        }
        if let Some(ref mut w) = self.writer {
            let _ = writeln!(
                w,
                "#{} | {} | {}",
                idx,
                err.replace(['\r', '\n'], " "),
                preview(sql)
            );
            if self.lines % 16 == 0 {
                let _ = w.flush();
            }
        }
    }
}

impl Drop for SharedErrorLog {
    fn drop(&mut self) {
        if let Some(ref mut w) = self.writer {
            let _ = w.flush();
        }
    }
}

async fn exec_on_worker(
    conn: &mut Conn,
    sql: &str,
    stop: &AtomicU8,
    fallback_off: u64,
) -> Result<Result<u64, sqlx::Error>, Outcome> {
    let started = Instant::now();
    let fut = conn.exec(sql);
    tokio::pin!(fut);
    loop {
        if stop.load(Ordering::SeqCst) != STOP_NONE {
            return Err(Outcome::Stopped {
                cancel: stop.load(Ordering::SeqCst) == STOP_CANCEL,
                offset: fallback_off,
            });
        }
        if started.elapsed() >= STATEMENT_TIMEOUT {
            return Err(Outcome::ConnError {
                msg: format!(
                    "Timeout {} detik saat menjalankan statement | {}",
                    STATEMENT_TIMEOUT.as_secs(),
                    preview(sql)
                ),
                offset: fallback_off,
            });
        }
        match tokio::time::timeout(STOP_POLL, &mut fut).await {
            Ok(Ok(n)) => return Ok(Ok(n)),
            Ok(Err(e)) => {
                if is_conn_error(&e) {
                    return Err(Outcome::ConnError {
                        msg: format!("{} | {}", e, preview(sql)),
                        offset: fallback_off,
                    });
                }
                return Ok(Err(e));
            }
            Err(_) => continue,
        }
    }
}

enum ParallelWorkerCmd {
    SqlBatch {
        seq: u64,
        batch: Vec<Stmt>,
        end_offset: u64,
        allow_dup_skip: bool,
    },
    CsvBatch {
        seq: u64,
        batch: CsvBatch,
    },
    Single {
        sql: String,
    },
}

enum ParallelWorkerDone {
    Ok {
        worker_id: usize,
        seq: u64,
        end_offset: u64,
        delta: Snapshot,
    },
    BarrierOk { worker_id: usize },
    Err { err: Outcome },
}

fn handle_parallel_done(
    done: ParallelWorkerDone,
    watermark: &mut Watermark,
    committed_off_shared: &AtomicU64,
    free_workers: &mut std::collections::VecDeque<usize>,
    in_flight: &mut usize,
    prog: &Progress,
) -> Result<(), Outcome> {
    match done {
        ParallelWorkerDone::Ok {
            worker_id,
            seq,
            end_offset,
            delta,
        } => {
            *in_flight = in_flight.saturating_sub(1);
            free_workers.push_back(worker_id);
            if let Some((new_off, snap)) = watermark.mark_done_delta(seq, end_offset, delta) {
                committed_off_shared.store(new_off, Ordering::Relaxed);
                prog.mark_committed(new_off, snap);
            }
            prog.emit_tick(watermark.committed_off, 0, false);
            Ok(())
        }
        ParallelWorkerDone::BarrierOk { worker_id } => {
            *in_flight = in_flight.saturating_sub(1);
            free_workers.push_back(worker_id);
            Ok(())
        }
        ParallelWorkerDone::Err { mut err } => {
            *in_flight = in_flight.saturating_sub(1);
            // Always report the latest contiguous committed offset so reconnect never rewinds behind it.
            match &mut err {
                Outcome::SqlError { offset, .. }
                | Outcome::ConnError { offset, .. }
                | Outcome::Fatal { offset, .. }
                | Outcome::Stopped { offset, .. } => {
                    if watermark.committed_off > *offset {
                        *offset = watermark.committed_off;
                    }
                }
                Outcome::Completed => {}
            }
            Err(err)
        }
    }
}

async fn drain_in_flight_on_stop(
    done_rx: &mut mpsc::UnboundedReceiver<ParallelWorkerDone>,
    watermark: &mut Watermark,
    committed_off_shared: &AtomicU64,
    free_workers: &mut std::collections::VecDeque<usize>,
    in_flight: &mut usize,
    prog: &Progress,
) {
    let deadline = Instant::now() + STOP_DRAIN_TIMEOUT;
    while *in_flight > 0 {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            crate::commands::log_msg(&format!(
                "[dbms_import] drain worker paralel timeout {}s ({} worker masih aktif), melepas koneksi",
                STOP_DRAIN_TIMEOUT.as_secs(),
                *in_flight
            ));
            break;
        }
        match tokio::time::timeout(remaining.min(STOP_POLL), done_rx.recv()).await {
            Ok(Some(done)) => {
                let _ = handle_parallel_done(
                    done,
                    watermark,
                    committed_off_shared,
                    free_workers,
                    in_flight,
                    prog,
                );
            }
            Ok(None) => break,
            Err(_) => continue,
        }
    }
}

async fn drain_in_flight_checked(
    done_rx: &mut mpsc::UnboundedReceiver<ParallelWorkerDone>,
    watermark: &mut Watermark,
    committed_off_shared: &AtomicU64,
    free_workers: &mut std::collections::VecDeque<usize>,
    in_flight: &mut usize,
    stop: &AtomicU8,
    prog: &Progress,
) -> Result<(), Outcome> {
    while *in_flight > 0 {
        let sig = stop.load(Ordering::SeqCst);
        if sig != STOP_NONE {
            drain_in_flight_on_stop(
                done_rx,
                watermark,
                committed_off_shared,
                free_workers,
                in_flight,
                prog,
            )
            .await;
            return Err(Outcome::Stopped {
                cancel: sig == STOP_CANCEL,
                offset: watermark.committed_off,
            });
        }
        match tokio::time::timeout(STOP_POLL, done_rx.recv()).await {
            Ok(Some(done)) => {
                handle_parallel_done(
                    done,
                    watermark,
                    committed_off_shared,
                    free_workers,
                    in_flight,
                    prog,
                )?;
            }
            Ok(None) => break,
            Err(_) => prog.emit_tick(watermark.committed_off, 0, false),
        }
    }
    Ok(())
}

fn fill_parallel_sql_batch<'a>(batch: &'a [Stmt], buf: &'a mut String) -> &'a str {
    if batch.len() == 1 {
        return &batch[0].sql;
    }
    let joined_len: usize = batch.iter().map(|s| s.sql.len() + 2).sum();
    buf.clear();
    buf.reserve(joined_len + 16);
    buf.push_str("BEGIN;\n");
    for s in batch {
        buf.push_str(&s.sql);
        buf.push_str(";\n");
    }
    buf.push_str("COMMIT;\n");
    buf.as_str()
}

#[allow(clippy::too_many_arguments)]
async fn drive_sql_parallel(
    conns: Vec<Conn>,
    dialect: Dialect,
    stop: &AtomicU8,
    prog: &Progress,
    skip_errors: bool,
    resume: u64,
    batch_max_bytes: usize,
    rx: &mut mpsc::Receiver<ReaderMsg>,
) -> Result<(), Outcome> {
    let worker_count = conns.len();
    let mut watermark = Watermark::new_with_snapshot(resume, prog.committed_snapshot());
    let committed_off_shared = Arc::new(AtomicU64::new(resume));
    let err_log = Arc::new(Mutex::new(SharedErrorLog::new(prog.error_log.clone())));
    let (done_tx, mut done_rx) = mpsc::unbounded_channel::<ParallelWorkerDone>();
    let mut worker_txs = Vec::with_capacity(worker_count);
    let mut free_workers: std::collections::VecDeque<usize> = (0..worker_count).collect();
    let mut in_flight: usize = 0;

    let mut worker_futures = Vec::with_capacity(worker_count);
    for (worker_id, mut conn) in conns.into_iter().enumerate() {
        let (cmd_tx, mut cmd_rx) = mpsc::channel::<ParallelWorkerCmd>(2);
        worker_txs.push(cmd_tx);
        let done_tx = done_tx.clone();
        let err_log = err_log.clone();
        let committed_off_shared = committed_off_shared.clone();
        worker_futures.push(async move {
            let mut batch_buf = String::new();
            while let Some(cmd) = cmd_rx.recv().await {
                let cur_off = committed_off_shared.load(Ordering::Relaxed);
                match cmd {
                    ParallelWorkerCmd::Single { sql } => {
                        match exec_on_worker(&mut conn, &sql, stop, cur_off).await {
                            Ok(Ok(n)) => {
                                prog.rows.fetch_add(n, Ordering::Relaxed);
                                prog.stmts.fetch_add(1, Ordering::Relaxed);
                                let _ = done_tx.send(ParallelWorkerDone::BarrierOk { worker_id });
                            }
                            Ok(Err(e)) => {
                                if is_mysql_restore_old_var_null_err(dialect, &sql, &e) {
                                    prog.stmts.fetch_add(1, Ordering::Relaxed);
                                    let _ = done_tx.send(ParallelWorkerDone::BarrierOk { worker_id });
                                } else if skip_errors {
                                    let idx = prog.stmts.load(Ordering::Relaxed)
                                        + prog.failed.load(Ordering::Relaxed)
                                        + 1;
                                    prog.failed.fetch_add(1, Ordering::Relaxed);
                                    err_log.lock().write(idx, &sql, &e.to_string());
                                    let _ = done_tx.send(ParallelWorkerDone::BarrierOk { worker_id });
                                } else {
                                    let _ = done_tx.send(ParallelWorkerDone::Err {
                                        err: Outcome::SqlError {
                                            msg: format!("{} | {}", e, preview(&sql)),
                                            offset: cur_off,
                                        },
                                    });
                                    break;
                                }
                            }
                            Err(o) => {
                                let _ = done_tx.send(ParallelWorkerDone::Err { err: o });
                                break;
                            }
                        }
                    }
                    ParallelWorkerCmd::SqlBatch {
                        seq,
                        batch,
                        end_offset,
                        allow_dup_skip,
                    } => {
                        let joined = fill_parallel_sql_batch(&batch, &mut batch_buf);
                        match exec_on_worker(&mut conn, joined, stop, cur_off).await {
                            Ok(Ok(n)) => {
                                let sc = batch.len() as u64;
                                prog.rows.fetch_add(n, Ordering::Relaxed);
                                prog.stmts.fetch_add(sc, Ordering::Relaxed);
                                let _ = done_tx.send(ParallelWorkerDone::Ok {
                                    worker_id,
                                    seq,
                                    end_offset,
                                    delta: Snapshot {
                                        stmts: sc,
                                        rows: n,
                                        failed: 0,
                                    },
                                });
                            }
                            Ok(Err(e)) => {
                                let _ = tokio::time::timeout(
                                    CONNECT_TIMEOUT,
                                    conn.exec("ROLLBACK"),
                                )
                                .await;
                                let replay_dup_fallback =
                                    allow_dup_skip && is_mysql_duplicate_entry_err(dialect, &e);
                                if !skip_errors && !replay_dup_fallback {
                                    let first_idx = prog.stmts.load(Ordering::Relaxed)
                                        + prog.failed.load(Ordering::Relaxed)
                                        + 1;
                                    let first_sql =
                                        batch.first().map(|s| s.sql.as_str()).unwrap_or("");
                                    let _ = done_tx.send(ParallelWorkerDone::Err {
                                        err: Outcome::SqlError {
                                            msg: format!(
                                                "Batch paralel mulai statement #{} ({} statement) gagal: {} | {}",
                                                first_idx,
                                                batch.len(),
                                                e,
                                                preview(first_sql)
                                            ),
                                            offset: cur_off,
                                        },
                                    });
                                    break;
                                }
                                let mut fatal = None;
                                let mut delta = Snapshot::default();
                                for s in &batch {
                                    match exec_on_worker(&mut conn, &s.sql, stop, cur_off).await {
                                        Ok(Ok(n)) => {
                                            prog.rows.fetch_add(n, Ordering::Relaxed);
                                            prog.stmts.fetch_add(1, Ordering::Relaxed);
                                            delta.rows += n;
                                            delta.stmts += 1;
                                        }
                                        Ok(Err(se)) => {
                                            if allow_dup_skip
                                                && is_mysql_duplicate_entry_err(dialect, &se)
                                            {
                                                // Batch was already dispatched before a prior pause/disconnect
                                                // and committed server-side without ACK. Skip duplicate row safely.
                                                prog.stmts.fetch_add(1, Ordering::Relaxed);
                                                delta.stmts += 1;
                                                continue;
                                            }
                                            if !skip_errors {
                                                fatal = Some(Outcome::SqlError {
                                                    msg: format!(
                                                        "Statement dalam batch paralel gagal: {} | {}",
                                                        se,
                                                        preview(&s.sql)
                                                    ),
                                                    offset: cur_off,
                                                });
                                                break;
                                            }
                                            if is_mysql_tx_rollback_err(dialect, &se) {
                                                fatal = Some(Outcome::ConnError {
                                                    msg: format!(
                                                        "MySQL deadlock/lock timeout saat replay batch paralel: {}",
                                                        se
                                                    ),
                                                    offset: cur_off,
                                                });
                                                break;
                                            }
                                            let idx = prog.stmts.load(Ordering::Relaxed)
                                                + prog.failed.load(Ordering::Relaxed)
                                                + 1;
                                            prog.failed.fetch_add(1, Ordering::Relaxed);
                                            delta.failed += 1;
                                            err_log.lock().write(idx, &s.sql, &se.to_string());
                                        }
                                        Err(o) => {
                                            fatal = Some(o);
                                            break;
                                        }
                                    }
                                }
                                if let Some(o) = fatal {
                                    let _ = done_tx.send(ParallelWorkerDone::Err { err: o });
                                    break;
                                }
                                let _ = done_tx.send(ParallelWorkerDone::Ok {
                                    worker_id,
                                    seq,
                                    end_offset,
                                    delta,
                                });
                            }
                            Err(o) => {
                                let _ = done_tx.send(ParallelWorkerDone::Err { err: o });
                                break;
                            }
                        }
                    }
                    ParallelWorkerCmd::CsvBatch { .. } => {}
                }
            }
        });
    }
    drop(done_tx);

    let committed_off_for_select = committed_off_shared.clone();
    let prior_hints = take_import_resume_hints(&prog.import_id);
    let saved_hints_slot = Arc::new(Mutex::new(ImportResumeHints::default()));
    let saved_hints_for_coord = saved_hints_slot.clone();
    let coord = async move {
        let mut carry: Option<ReaderMsg> = None;
        let mut table_locked = false;
        let mut last_end = resume;
        let prior_confirmed = prior_hints.confirmed_ranges;
        let prior_maybe = prior_hints.maybe_committed_ranges;
        loop {
            while let Ok(done) = done_rx.try_recv() {
                if let Err(err) = handle_parallel_done(
                    done,
                    &mut watermark,
                    &committed_off_shared,
                    &mut free_workers,
                    &mut in_flight,
                    prog,
                ) {
                    *saved_hints_for_coord.lock() =
                        watermark.snapshot_resume_hints(&prior_confirmed, &prior_maybe);
                    return Err(err);
                }
            }

            let sig = stop.load(Ordering::SeqCst);
            if sig != STOP_NONE {
                drain_in_flight_on_stop(
                    &mut done_rx,
                    &mut watermark,
                    &committed_off_shared,
                    &mut free_workers,
                    &mut in_flight,
                    prog,
                )
                .await;
                *saved_hints_for_coord.lock() =
                    watermark.snapshot_resume_hints(&prior_confirmed, &prior_maybe);
                return Err(Outcome::Stopped {
                    cancel: sig == STOP_CANCEL,
                    offset: watermark.committed_off,
                });
            }

            let msg = match carry.take() {
                Some(m) => m,
                None => match tokio::time::timeout(STOP_POLL, rx.recv()).await {
                    Ok(Some(m)) => m,
                    Ok(None) => {
                        *saved_hints_for_coord.lock() =
                            watermark.snapshot_resume_hints(&prior_confirmed, &prior_maybe);
                        return Err(Outcome::Fatal {
                            msg: "Pembaca file berhenti tiba-tiba".to_string(),
                            offset: watermark.committed_off,
                        });
                    }
                    Err(_) => {
                        prog.emit_tick(watermark.committed_off, 0, false);
                        continue;
                    }
                },
            };

            match msg {
                ReaderMsg::Eof => {
                    if let Err(err) = drain_in_flight_checked(
                        &mut done_rx,
                        &mut watermark,
                        &committed_off_shared,
                        &mut free_workers,
                        &mut in_flight,
                        stop,
                        prog,
                    )
                    .await
                    {
                        *saved_hints_for_coord.lock() =
                            watermark.snapshot_resume_hints(&prior_confirmed, &prior_maybe);
                        return Err(err);
                    }
                    return Ok(());
                }
                ReaderMsg::Err(e) => {
                    drain_in_flight_on_stop(
                        &mut done_rx,
                        &mut watermark,
                        &committed_off_shared,
                        &mut free_workers,
                        &mut in_flight,
                        prog,
                    )
                    .await;
                    *saved_hints_for_coord.lock() =
                        watermark.snapshot_resume_hints(&prior_confirmed, &prior_maybe);
                    return Err(Outcome::Fatal {
                        msg: e,
                        offset: watermark.committed_off,
                    });
                }
                ReaderMsg::Stmt(first) => {
                    let stmt_start = last_end;
                    last_end = first.end_offset;
                    if offset_in_ranges(first.end_offset, &prior_confirmed) {
                        continue;
                    }
                    if !table_locked && is_insert_like(&first.sql) {
                        let batch_start = stmt_start;
                        let mut batch: Vec<Stmt> = Vec::new();
                        let mut bytes = first.sql.len();
                        let mut end_offset = first.end_offset;
                        batch.push(first);
                        while batch.len() < BATCH_MAX_STATEMENTS && bytes < batch_max_bytes {
                            match rx.try_recv() {
                                Ok(ReaderMsg::Stmt(s)) if is_insert_like(&s.sql) => {
                                    if offset_in_ranges(s.end_offset, &prior_confirmed) {
                                        carry = Some(ReaderMsg::Stmt(s));
                                        break;
                                    }
                                    let next_len = s.sql.len() + 2;
                                    if bytes + next_len > batch_max_bytes {
                                        carry = Some(ReaderMsg::Stmt(s));
                                        break;
                                    }
                                    bytes += next_len;
                                    end_offset = s.end_offset;
                                    last_end = s.end_offset;
                                    batch.push(s);
                                }
                                Ok(other) => {
                                    carry = Some(other);
                                    break;
                                }
                                Err(_) => break,
                            }
                        }

                        while free_workers.is_empty() {
                            if stop.load(Ordering::SeqCst) != STOP_NONE {
                                break;
                            }
                            match tokio::time::timeout(STOP_POLL, done_rx.recv()).await {
                                Ok(Some(done)) => {
                                    if let Err(err) = handle_parallel_done(
                                        done,
                                        &mut watermark,
                                        &committed_off_shared,
                                        &mut free_workers,
                                        &mut in_flight,
                                        prog,
                                    ) {
                                        *saved_hints_for_coord.lock() = watermark
                                            .snapshot_resume_hints(&prior_confirmed, &prior_maybe);
                                        return Err(err);
                                    }
                                }
                                Ok(None) => {
                                    *saved_hints_for_coord.lock() = watermark
                                        .snapshot_resume_hints(&prior_confirmed, &prior_maybe);
                                    return Err(Outcome::Fatal {
                                        msg: "Worker paralel berhenti tiba-tiba".to_string(),
                                        offset: watermark.committed_off,
                                    });
                                }
                                Err(_) => prog.emit_tick(watermark.committed_off, 0, false),
                            }
                        }

                        if let Some(wid) = free_workers.pop_front() {
                            let seq = watermark.alloc_seq();
                            watermark.track_in_flight(seq, batch_start, end_offset);
                            let allow_dup_skip =
                                ranges_overlap(batch_start, end_offset, &prior_maybe);
                            in_flight += 1;
                            if worker_txs[wid]
                                .send(ParallelWorkerCmd::SqlBatch {
                                    seq,
                                    batch,
                                    end_offset,
                                    allow_dup_skip,
                                })
                                .await
                                .is_err()
                            {
                                *saved_hints_for_coord.lock() = watermark
                                    .snapshot_resume_hints(&prior_confirmed, &prior_maybe);
                                return Err(Outcome::ConnError {
                                    msg: "Koneksi worker paralel terputus".to_string(),
                                    offset: watermark.committed_off,
                                });
                            }
                        }
                    } else {
                        // Barrier: wait for all in-flight batches to commit before running non-INSERT SQL.
                        drain_in_flight_checked(
                            &mut done_rx,
                            &mut watermark,
                            &committed_off_shared,
                            &mut free_workers,
                            &mut in_flight,
                            stop,
                            prog,
                        )
                        .await?;
                        let kw = first_keyword(&first.sql);
                        if kw == "LOCK" {
                            table_locked = true;
                        } else if kw == "UNLOCK" {
                            table_locked = false;
                        }
                        if matches!(
                            kw.as_str(),
                            "BEGIN" | "START" | "COMMIT" | "ROLLBACK" | "END"
                        ) {
                            watermark.advance_barrier(first.end_offset);
                            committed_off_shared.store(watermark.committed_off, Ordering::Relaxed);
                            prog.mark_committed(watermark.committed_off, prog.snapshot());
                            continue;
                        }
                        let targets: Vec<usize> = if matches!(kw.as_str(), "SET" | "USE") {
                            (0..worker_count).collect()
                        } else {
                            vec![0]
                        };
                        for wid in targets {
                            if let Some(pos) = free_workers.iter().position(|&id| id == wid) {
                                free_workers.remove(pos);
                            }
                            in_flight += 1;
                            if worker_txs[wid]
                                .send(ParallelWorkerCmd::Single {
                                    sql: first.sql.clone(),
                                })
                                .await
                                .is_err()
                            {
                                return Err(Outcome::ConnError {
                                    msg: "Koneksi worker paralel terputus".to_string(),
                                    offset: watermark.committed_off,
                                });
                            }
                        }
                        drain_in_flight_checked(
                            &mut done_rx,
                            &mut watermark,
                            &committed_off_shared,
                            &mut free_workers,
                            &mut in_flight,
                            stop,
                            prog,
                        )
                        .await?;
                        watermark.advance_barrier(first.end_offset);
                        watermark.committed_snap = prog.snapshot();
                        committed_off_shared.store(watermark.committed_off, Ordering::Relaxed);
                        prog.mark_committed(watermark.committed_off, watermark.committed_snap);
                        prog.emit_tick(watermark.committed_off, 0, false);
                    }
                }
            }
        }
    };

    let coord_res = tokio::select! {
        res = coord => res,
        _ = futures_util::future::join_all(worker_futures) => {
            Err(Outcome::ConnError {
                msg: "Semua worker paralel berhenti tak terduga.".to_string(),
                offset: committed_off_for_select.load(Ordering::Relaxed),
            })
        }
    };
    if coord_res.is_err() {
        let hints = std::mem::take(&mut *saved_hints_slot.lock());
        store_import_resume_hints(&prog.import_id, hints);
    } else {
        clear_import_resume_hints(&prog.import_id);
    }
    coord_res
}

async fn drive_csv_parallel(
    conns: Vec<Conn>,
    dialect: Dialect,
    stop: &AtomicU8,
    prog: &Progress,
    skip_errors: bool,
    resume: u64,
    rx: &mut mpsc::Receiver<CsvReaderMsg>,
) -> Result<(), Outcome> {
    let worker_count = conns.len();
    let mut watermark = Watermark::new_with_snapshot(resume, prog.committed_snapshot());
    let committed_off_shared = Arc::new(AtomicU64::new(resume));
    let err_log = Arc::new(Mutex::new(SharedErrorLog::new(prog.error_log.clone())));
    let (done_tx, mut done_rx) = mpsc::unbounded_channel::<ParallelWorkerDone>();
    let mut worker_txs = Vec::with_capacity(worker_count);
    let mut free_workers: std::collections::VecDeque<usize> = (0..worker_count).collect();
    let mut in_flight: usize = 0;

    let mut worker_futures = Vec::with_capacity(worker_count);
    for (worker_id, mut conn) in conns.into_iter().enumerate() {
        let (cmd_tx, mut cmd_rx) = mpsc::channel::<ParallelWorkerCmd>(2);
        worker_txs.push(cmd_tx);
        let done_tx = done_tx.clone();
        let err_log = err_log.clone();
        let committed_off_shared = committed_off_shared.clone();
        worker_futures.push(async move {
            let mut one_sql = String::new();
            while let Some(cmd) = cmd_rx.recv().await {
                let cur_off = committed_off_shared.load(Ordering::Relaxed);
                if let ParallelWorkerCmd::CsvBatch { seq, batch } = cmd {
                    match exec_on_worker(&mut conn, &batch.sql, stop, cur_off).await {
                        Ok(Ok(n)) => {
                            let affected = if n > 0 { n } else { batch.row_count };
                            prog.rows.fetch_add(affected, Ordering::Relaxed);
                            prog.stmts.fetch_add(1, Ordering::Relaxed);
                            let _ = done_tx.send(ParallelWorkerDone::Ok {
                                worker_id,
                                seq,
                                end_offset: batch.end_offset,
                                delta: Snapshot {
                                    stmts: 1,
                                    rows: affected,
                                    failed: 0,
                                },
                            });
                        }
                        Ok(Err(e)) => {
                            if skip_errors && !batch.row_ranges.is_empty() {
                                let mut fatal = None;
                                let mut delta = Snapshot::default();
                                for &(row_num, tup_start, tup_end) in &batch.row_ranges {
                                    one_sql.clear();
                                    one_sql.push_str(&batch.insert_prefix);
                                    one_sql.push_str(&batch.sql[tup_start..tup_end]);
                                    match exec_on_worker(&mut conn, &one_sql, stop, cur_off).await {
                                        Ok(Ok(n)) => {
                                            let affected = if n > 0 { n } else { 1 };
                                            prog.rows.fetch_add(affected, Ordering::Relaxed);
                                            prog.stmts.fetch_add(1, Ordering::Relaxed);
                                            delta.rows += affected;
                                            delta.stmts += 1;
                                        }
                                        Ok(Err(re)) => {
                                            if is_mysql_tx_rollback_err(dialect, &re) {
                                                fatal = Some(Outcome::ConnError {
                                                    msg: format!(
                                                        "MySQL deadlock/lock timeout saat replay CSV paralel: {}",
                                                        re
                                                    ),
                                                    offset: cur_off,
                                                });
                                                break;
                                            }
                                            prog.failed.fetch_add(1, Ordering::Relaxed);
                                            delta.failed += 1;
                                            err_log.lock().write(row_num, &one_sql, &re.to_string());
                                        }
                                        Err(o) => {
                                            fatal = Some(o);
                                            break;
                                        }
                                    }
                                }
                                if let Some(o) = fatal {
                                    let _ = done_tx.send(ParallelWorkerDone::Err { err: o });
                                    break;
                                }
                                let _ = done_tx.send(ParallelWorkerDone::Ok {
                                    worker_id,
                                    seq,
                                    end_offset: batch.end_offset,
                                    delta,
                                });
                            } else {
                                let _ = done_tx.send(ParallelWorkerDone::Err {
                                    err: Outcome::SqlError {
                                        msg: format!(
                                            "Batch CSV paralel ({} baris) gagal: {} | {}",
                                            batch.row_count,
                                            e,
                                            preview(&batch.sql)
                                        ),
                                        offset: cur_off,
                                    },
                                });
                                break;
                            }
                        }
                        Err(o) => {
                            let _ = done_tx.send(ParallelWorkerDone::Err { err: o });
                            break;
                        }
                    }
                }
            }
        });
    }
    drop(done_tx);

    let committed_off_for_select = committed_off_shared.clone();
    let coord = async move {
        loop {
            while let Ok(done) = done_rx.try_recv() {
                handle_parallel_done(
                    done,
                    &mut watermark,
                    &committed_off_shared,
                    &mut free_workers,
                    &mut in_flight,
                    prog,
                )?;
            }

            let sig = stop.load(Ordering::SeqCst);
            if sig != STOP_NONE {
                drain_in_flight_on_stop(
                    &mut done_rx,
                    &mut watermark,
                    &committed_off_shared,
                    &mut free_workers,
                    &mut in_flight,
                    prog,
                )
                .await;
                return Err(Outcome::Stopped {
                    cancel: sig == STOP_CANCEL,
                    offset: watermark.committed_off,
                });
            }

            let msg = match tokio::time::timeout(STOP_POLL, rx.recv()).await {
                Ok(Some(m)) => m,
                Ok(None) => {
                    return Err(Outcome::Fatal {
                        msg: "Pembaca CSV berhenti tiba-tiba".to_string(),
                        offset: watermark.committed_off,
                    });
                }
                Err(_) => {
                    prog.emit_tick(watermark.committed_off, 0, false);
                    continue;
                }
            };

            match msg {
                CsvReaderMsg::Eof => {
                    drain_in_flight_checked(
                        &mut done_rx,
                        &mut watermark,
                        &committed_off_shared,
                        &mut free_workers,
                        &mut in_flight,
                        stop,
                        prog,
                    )
                    .await?;
                    return Ok(());
                }
                CsvReaderMsg::Err(e) => {
                    drain_in_flight_on_stop(
                        &mut done_rx,
                        &mut watermark,
                        &committed_off_shared,
                        &mut free_workers,
                        &mut in_flight,
                        prog,
                    )
                    .await;
                    return Err(Outcome::Fatal {
                        msg: e,
                        offset: watermark.committed_off,
                    });
                }
                CsvReaderMsg::SkippedRow { row_num, err, snippet } => {
                    prog.failed.fetch_add(1, Ordering::Relaxed);
                    err_log.lock().write(row_num, &snippet, &err);
                }
                CsvReaderMsg::PgCopy(_) => {
                    return Err(Outcome::Fatal {
                        msg: "Mode COPY PostgreSQL tidak memakai worker paralel".to_string(),
                        offset: watermark.committed_off,
                    });
                }
                CsvReaderMsg::Batch(batch) => {
                    while free_workers.is_empty() {
                        if stop.load(Ordering::SeqCst) != STOP_NONE {
                            break;
                        }
                        match tokio::time::timeout(STOP_POLL, done_rx.recv()).await {
                            Ok(Some(done)) => {
                                handle_parallel_done(
                                    done,
                                    &mut watermark,
                                    &committed_off_shared,
                                    &mut free_workers,
                                    &mut in_flight,
                                    prog,
                                )?;
                            }
                            Ok(None) => {
                                return Err(Outcome::Fatal {
                                    msg: "Worker paralel CSV berhenti tiba-tiba".to_string(),
                                    offset: watermark.committed_off,
                                });
                            }
                            Err(_) => prog.emit_tick(watermark.committed_off, 0, false),
                        }
                    }
                    if let Some(wid) = free_workers.pop_front() {
                        let seq = watermark.alloc_seq();
                        in_flight += 1;
                        if worker_txs[wid]
                            .send(ParallelWorkerCmd::CsvBatch { seq, batch })
                            .await
                            .is_err()
                        {
                            return Err(Outcome::ConnError {
                                msg: "Koneksi worker paralel CSV terputus".to_string(),
                                offset: watermark.committed_off,
                            });
                        }
                    }
                }
            }
        }
    };

    let coord_res = tokio::select! {
        res = coord => res,
        _ = futures_util::future::join_all(worker_futures) => {
            Err(Outcome::ConnError {
                msg: "Semua worker paralel berhenti tak terduga.".to_string(),
                offset: committed_off_for_select.load(Ordering::Relaxed),
            })
        }
    };
    coord_res
}

async fn drive(ex: &mut Exec<'_>, rx: &mut mpsc::Receiver<ReaderMsg>) -> Result<(), Outcome> {
    let mut carry: Option<ReaderMsg> = None;
    loop {
        let sig = ex.stop.load(Ordering::SeqCst);
        if sig != STOP_NONE {
            if sig == STOP_PAUSE {
                ex.commit().await?;
            }
            return Err(Outcome::Stopped { cancel: sig == STOP_CANCEL, offset: ex.committed_off });
        }
        let msg = match carry.take() {
            Some(m) => m,
            None => match tokio::time::timeout(STOP_POLL, rx.recv()).await {
                Ok(Some(m)) => m,
                Ok(None) => {
                    return Err(Outcome::Fatal {
                        msg: "Pembaca file berhenti tiba-tiba".to_string(),
                        offset: ex.committed_off,
                    })
                }
                Err(_) => {
                    ex.prog.emit_tick(ex.committed_off, 0, false);
                    continue;
                }
            },
        };
        match msg {
            ReaderMsg::Eof => {
                ex.commit().await?;
                return Ok(());
            }
            ReaderMsg::Err(e) => {
                let _ = ex.commit().await;
                return Err(Outcome::Fatal { msg: e, offset: ex.committed_off });
            }
            ReaderMsg::Stmt(first) => {
                let mut batch: Vec<Stmt> = Vec::new();
                if is_insert_like(&first.sql) {
                    let mut bytes = first.sql.len();
                    batch.push(first);
                    while batch.len() < BATCH_MAX_STATEMENTS && bytes < ex.batch_max_bytes {
                        match rx.try_recv() {
                            Ok(ReaderMsg::Stmt(s)) if is_insert_like(&s.sql) => {
                                let next_len = s.sql.len() + 2;
                                if bytes + next_len > ex.batch_max_bytes {
                                    carry = Some(ReaderMsg::Stmt(s));
                                    break;
                                }
                                bytes += next_len;
                                batch.push(s);
                            }
                            Ok(other) => {
                                carry = Some(other);
                                break;
                            }
                            Err(_) => break,
                        }
                    }
                    if batch.len() == 1 {
                        let s = batch.pop().unwrap();
                        ex.exec_single(&s).await?;
                    } else {
                        ex.exec_batch(&batch).await?;
                    }
                } else {
                    ex.exec_single(&first).await?;
                }
                ex.prog.emit_tick(ex.committed_off, 0, false);
            }
        }
    }
}

pub async fn run_import(
    resolver: ConfigResolver,
    req: DbImportRequest,
    stop: Arc<AtomicU8>,
    cb: ImportCallback,
) {
    run_import_inner(resolver, req, None, stop, cb).await;
}

pub async fn run_import_registered(
    resolver: ConfigResolver,
    req: DbImportRequest,
    epoch: u64,
    stop: Arc<AtomicU8>,
    cb: ImportCallback,
) {
    run_import_inner(resolver, req, Some(epoch), stop, cb).await;
}

async fn run_import_inner(
    resolver: ConfigResolver,
    req: DbImportRequest,
    epoch: Option<u64>,
    stop: Arc<AtomicU8>,
    cb: ImportCallback,
) {
    let finish_registration = |id: &str| {
        if let Some(ep) = epoch {
            unregister_import_if_matches(id, ep);
        }
    };
    let mut resume = req.start_offset.unwrap_or(0);
    let total_bytes = std::fs::metadata(&req.file_path).map(|m| m.len()).unwrap_or(0);
    let error_log = format!("{}.import-errors.log", req.file_path);
    let prog = Progress {
        import_id: req.import_id.clone(),
        started: Instant::now(),
        total_bytes,
        file_pos: Arc::new(AtomicU64::new(0)),
        stmts: AtomicU64::new(0),
        rows: AtomicU64::new(0),
        failed: AtomicU64::new(0),
        attempt: AtomicU32::new(0),
        committed_off: AtomicU64::new(resume),
        committed_snap: Mutex::new(Snapshot::default()),
        cb,
        error_log: if req.on_error.as_deref() == Some("skip") { error_log } else { String::new() },
        last_emit: Mutex::new(Instant::now() - EMIT_INTERVAL),
        rate: Mutex::new(RateState { at: Instant::now(), rows: 0, ema: 0.0 }),
    };

    let mut attempt: u32 = 0;
    let mut total_progress_retries: u32 = 0;
    prog.emit_tick(resume, 0, true);

    loop {
        let outcome = attempt_once(&resolver, &req, &stop, &prog, None, resume, attempt > 0 || total_progress_retries > 0).await;
        let is_csv = req.mode.as_deref() == Some("csv");
        let unit_label = if is_csv { "baris" } else { "statement" };
        match outcome {
            Outcome::Completed => {
                clear_import_resume_hints(&req.import_id);
                finish_registration(&req.import_id);
                let msg = if prog.failed.load(Ordering::Relaxed) > 0 {
                    format!(
                        "Import selesai. {} {} dilewati, lihat log: {}",
                        prog.failed.load(Ordering::Relaxed),
                        unit_label,
                        prog.error_log
                    )
                } else {
                    "Import selesai".to_string()
                };
                prog.emit_final("completed", msg, 0, false);
                return;
            }
            Outcome::Stopped { cancel, offset } => {
                finish_registration(&req.import_id);
                if cancel {
                    prog.emit_final("cancelled", "Import dibatalkan".to_string(), offset, true);
                } else {
                    prog.emit_final("paused", "Import dijeda".to_string(), offset, true);
                }
                return;
            }
            Outcome::SqlError { msg, offset } => {
                finish_registration(&req.import_id);
                prog.emit_final("error", msg, offset, true);
                return;
            }
            Outcome::Fatal { msg, offset } => {
                finish_registration(&req.import_id);
                prog.emit_final("error", msg, offset, false);
                return;
            }
            Outcome::ConnError { msg, offset } => {
                let safe_off = prog.committed_offset().max(offset);
                let made_progress = safe_off > resume;
                prog.restore(prog.committed_snapshot());
                resume = safe_off;

                let wait_secs = if made_progress {
                    total_progress_retries += 1;
                    if total_progress_retries > MAX_TOTAL_PROGRESS_RETRIES {
                        finish_registration(&req.import_id);
                        prog.emit_final(
                            "error",
                            format!(
                                "Koneksi terputus terlalu sering ({} kali pemulihan): {}",
                                total_progress_retries - 1,
                                msg
                            ),
                            resume,
                            true,
                        );
                        return;
                    }
                    attempt = 0;
                    prog.attempt.store(0, Ordering::Relaxed);
                    prog.emit_final(
                        "reconnecting",
                        format!(
                            "Koneksi terputus setelah progres tersimpan ({}). Menyambung ulang cepat...",
                            msg
                        ),
                        resume,
                        true,
                    );
                    RETRY_BACKOFF_SECS[0]
                } else {
                    attempt += 1;
                    prog.attempt.store(attempt, Ordering::Relaxed);
                    if attempt > MAX_RECONNECTS {
                        finish_registration(&req.import_id);
                        prog.emit_final(
                            "error",
                            format!("Koneksi terputus dan gagal tersambung ulang: {}", msg),
                            resume,
                            true,
                        );
                        return;
                    }
                    prog.emit_final(
                        "reconnecting",
                        format!(
                            "Koneksi bermasalah ({}). Menyambung ulang ({}/{})...",
                            msg, attempt, MAX_RECONNECTS
                        ),
                        resume,
                        true,
                    );
                    RETRY_BACKOFF_SECS
                        .get((attempt - 1) as usize)
                        .copied()
                        .unwrap_or(8)
                };

                let wait = Duration::from_secs(wait_secs);
                let mut waited = Duration::ZERO;
                while waited < wait {
                    if stop.load(Ordering::SeqCst) != STOP_NONE {
                        break;
                    }
                    tokio::time::sleep(STOP_POLL).await;
                    waited += STOP_POLL;
                }
                let sig = stop.load(Ordering::SeqCst);
                if sig != STOP_NONE {
                    finish_registration(&req.import_id);
                    if sig == STOP_CANCEL {
                        prog.emit_final("cancelled", "Import dibatalkan".to_string(), resume, true);
                    } else {
                        prog.emit_final("paused", "Import dijeda".to_string(), resume, true);
                    }
                    return;
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Streaming CSV parser & importer
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct CsvField {
    value: String,
    quoted: bool,
}

#[derive(Clone, Debug)]
struct CsvRecord {
    fields: Vec<CsvField>,
    end_offset: u64,
}

fn parse_delimiter_byte(spec: Option<&str>) -> Result<u8, String> {
    match spec.unwrap_or(",") {
        "," => Ok(b','),
        ";" => Ok(b';'),
        "\t" | "\\t" | "tab" => Ok(b'\t'),
        "|" => Ok(b'|'),
        other if other.len() == 1 => {
            let b = other.as_bytes()[0];
            if b == b'"' || b == b'\n' || b == b'\r' {
                Err(format!("Delimiter CSV tidak valid: '{}'", other))
            } else {
                Ok(b)
            }
        }
        other => Err(format!("Delimiter CSV tidak valid: '{}'", other)),
    }
}

fn delimiter_to_string(delim: u8) -> String {
    match delim {
        b'\t' => "\t".to_string(),
        b => (b as char).to_string(),
    }
}

/// Reads one RFC-4180 record from `reader` starting at absolute byte offset `*offset`.
/// Returns `Ok(None)` at EOF, `Ok(Some(record))` for the next non-blank record.
fn read_csv_record<R: BufRead>(
    reader: &mut R,
    delim: u8,
    offset: &mut u64,
    strip_bom: &mut bool,
    record_num: u64,
) -> Result<Option<CsvRecord>, String> {
    let mut fields: Vec<CsvField> = Vec::new();
    let mut field_bytes: Vec<u8> = Vec::new();
    let mut bom_buf: Vec<u8> = Vec::new();

    let push_field = |fields: &mut Vec<CsvField>, buf: &mut Vec<u8>, quoted: bool| {
        let s = String::from_utf8_lossy(buf);
        let value = if quoted {
            s.into_owned()
        } else {
            s.trim().to_string()
        };
        buf.clear();
        fields.push(CsvField { value, quoted });
    };

    'record: loop {
        fields.clear();
        field_bytes.clear();
        let mut in_quotes = false;
        let mut quoted_field = false;
        let mut pending_quote_end = false;
        let mut pending_cr = false;
        let mut saw_any_byte = false;
        let mut field_has_non_ws = false;

        loop {
            let chunk = match reader.fill_buf() {
                Ok(c) => c,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(format!("Gagal membaca file CSV: {}", e)),
            };

            if chunk.is_empty() {
                if in_quotes {
                    return Err(format!(
                        "CSV tidak valid di baris data #{}: tanda kutip penutup tidak ditemukan",
                        record_num
                    ));
                }
                if !saw_any_byte && bom_buf.is_empty() {
                    return Ok(None);
                }
                if !bom_buf.is_empty() {
                    field_bytes.extend_from_slice(&bom_buf);
                    bom_buf.clear();
                }
                push_field(&mut fields, &mut field_bytes, quoted_field);
                if fields.len() == 1 && !fields[0].quoted && fields[0].value.is_empty() {
                    return Ok(None);
                }
                return Ok(Some(CsvRecord {
                    fields,
                    end_offset: *offset,
                }));
            }

            let mut consumed = 0usize;
            while consumed < chunk.len() {
                // Fast SIMD scan while inside a quoted field: copy straight to the next '"'.
                if in_quotes {
                    let rest = &chunk[consumed..];
                    saw_any_byte = true;
                    match memchr::memchr(b'"', rest) {
                        Some(rel) => {
                            if field_bytes.len() + rel > CSV_MAX_FIELD_BYTES {
                                consumed += rel;
                                *offset += rel as u64;
                                reader.consume(consumed);
                                return Err(format!(
                                    "Field CSV terlalu besar (> {} MB) di baris #{}",
                                    CSV_MAX_FIELD_BYTES / 1024 / 1024,
                                    record_num
                                ));
                            }
                            field_bytes.extend_from_slice(&rest[..rel]);
                            consumed += rel + 1;
                            *offset += (rel + 1) as u64;
                            in_quotes = false;
                            pending_quote_end = true;
                        }
                        None => {
                            let rest_len = rest.len();
                            if field_bytes.len() + rest_len > CSV_MAX_FIELD_BYTES {
                                reader.consume(consumed + rest_len);
                                *offset += rest_len as u64;
                                return Err(format!(
                                    "Field CSV terlalu besar (> {} MB) di baris #{}",
                                    CSV_MAX_FIELD_BYTES / 1024 / 1024,
                                    record_num
                                ));
                            }
                            field_bytes.extend_from_slice(rest);
                            consumed += rest_len;
                            *offset += rest_len as u64;
                        }
                    }
                    continue;
                }

                // Fast SIMD scan inside an unquoted field once non-whitespace has been seen.
                if !*strip_bom && !pending_cr && !pending_quote_end && !quoted_field && field_has_non_ws {
                    let rest = &chunk[consumed..];
                    match memchr::memchr3(delim, b'\n', b'\r', rest) {
                        Some(rel) => {
                            if field_bytes.len() + rel > CSV_MAX_FIELD_BYTES {
                                consumed += rel;
                                *offset += rel as u64;
                                reader.consume(consumed);
                                return Err(format!(
                                    "Field CSV terlalu besar (> {} MB) di baris #{}",
                                    CSV_MAX_FIELD_BYTES / 1024 / 1024,
                                    record_num
                                ));
                            }
                            field_bytes.extend_from_slice(&rest[..rel]);
                            consumed += rel;
                            *offset += rel as u64;
                            saw_any_byte = true;
                        }
                        None => {
                            let rest_len = rest.len();
                            if field_bytes.len() + rest_len > CSV_MAX_FIELD_BYTES {
                                reader.consume(consumed + rest_len);
                                *offset += rest_len as u64;
                                return Err(format!(
                                    "Field CSV terlalu besar (> {} MB) di baris #{}",
                                    CSV_MAX_FIELD_BYTES / 1024 / 1024,
                                    record_num
                                ));
                            }
                            field_bytes.extend_from_slice(rest);
                            consumed += rest_len;
                            *offset += rest_len as u64;
                            saw_any_byte = true;
                            continue;
                        }
                    }
                }

                let b = chunk[consumed];
                consumed += 1;
                *offset += 1;

                if *strip_bom {
                    if bom_buf.is_empty() && b == 0xEF {
                        bom_buf.push(b);
                        continue;
                    } else if bom_buf.len() == 1 && b == 0xBB {
                        bom_buf.push(b);
                        continue;
                    } else if bom_buf.len() == 2 && b == 0xBF {
                        bom_buf.clear();
                        *strip_bom = false;
                        continue;
                    } else {
                        *strip_bom = false;
                        if !bom_buf.is_empty() {
                            field_has_non_ws = bom_buf.iter().any(|c| !c.is_ascii_whitespace());
                            field_bytes.extend_from_slice(&bom_buf);
                            bom_buf.clear();
                            saw_any_byte = true;
                        }
                    }
                }

                if pending_cr {
                    if b == b'\n' {
                        reader.consume(consumed);
                    } else {
                        // CR alone terminated the previous record; rewind this byte.
                        consumed -= 1;
                        *offset -= 1;
                        reader.consume(consumed);
                    }
                    push_field(&mut fields, &mut field_bytes, quoted_field);
                    if fields.len() == 1 && !fields[0].quoted && fields[0].value.is_empty() {
                        continue 'record;
                    }
                    return Ok(Some(CsvRecord {
                        fields,
                        end_offset: *offset,
                    }));
                }

                if pending_quote_end {
                    pending_quote_end = false;
                    if b == b'"' {
                        // Escaped double quote inside quoted field.
                        field_bytes.push(b'"');
                        in_quotes = true;
                        continue;
                    }
                    // Otherwise fall through to normal delimiter/newline handling.
                }

                if b == b'"' && !quoted_field && !field_has_non_ws {
                    field_bytes.clear();
                    quoted_field = true;
                    in_quotes = true;
                    saw_any_byte = true;
                    continue;
                }

                if b == delim {
                    saw_any_byte = true;
                    push_field(&mut fields, &mut field_bytes, quoted_field);
                    quoted_field = false;
                    field_has_non_ws = false;
                    continue;
                }

                if b == b'\n' {
                    reader.consume(consumed);
                    push_field(&mut fields, &mut field_bytes, quoted_field);
                    if fields.len() == 1 && !fields[0].quoted && fields[0].value.is_empty() {
                        continue 'record;
                    }
                    return Ok(Some(CsvRecord {
                        fields,
                        end_offset: *offset,
                    }));
                }

                if b == b'\r' {
                    pending_cr = true;
                    continue;
                }

                saw_any_byte = true;
                if !b.is_ascii_whitespace() {
                    field_has_non_ws = true;
                }
                field_bytes.push(b);
                if field_bytes.len() > CSV_MAX_FIELD_BYTES {
                    reader.consume(consumed);
                    return Err(format!(
                        "Field CSV terlalu besar (> {} MB) di baris #{}",
                        CSV_MAX_FIELD_BYTES / 1024 / 1024,
                        record_num
                    ));
                }
            }

            reader.consume(consumed);
        }
    }
}

fn quote_ident(dialect: Dialect, ident: &str) -> String {
    match dialect {
        Dialect::MySql => format!("`{}`", ident.replace('`', "``")),
        Dialect::Postgres | Dialect::Sqlite => format!("\"{}\"", ident.replace('"', "\"\"")),
    }
}

fn write_csv_cell(dialect: Dialect, field: &CsvField, empty_as_null: bool, out: &mut String) {
    if !field.quoted && empty_as_null {
        let trimmed = field.value.trim();
        if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("NULL") {
            out.push_str("NULL");
            return;
        }
    }
    out.push('\'');
    let raw = field.value.as_bytes();
    let mut start = 0usize;
    match dialect {
        Dialect::MySql => {
            for i in 0..raw.len() {
                let esc = match raw[i] {
                    0 => "\\0",
                    b'\n' => "\\n",
                    b'\r' => "\\r",
                    b'\\' => "\\\\",
                    b'\'' => "\\'",
                    0x1a => "\\Z",
                    _ => continue,
                };
                if i > start {
                    // Safety: raw comes from UTF-8 `&str` and every matched byte is ASCII (< 0x80).
                    out.push_str(&field.value[start..i]);
                }
                out.push_str(esc);
                start = i + 1;
            }
        }
        Dialect::Postgres => {
            while let Some(rel) = memchr::memchr2(b'\'', 0, &raw[start..]) {
                let idx = start + rel;
                if idx > start {
                    out.push_str(&field.value[start..idx]);
                }
                if raw[idx] == b'\'' {
                    out.push_str("''");
                }
                start = idx + 1;
            }
        }
        Dialect::Sqlite => {
            while let Some(rel) = memchr::memchr(b'\'', &raw[start..]) {
                let idx = start + rel;
                if idx > start {
                    out.push_str(&field.value[start..idx]);
                }
                out.push_str("''");
                start = idx + 1;
            }
        }
    }
    if start < raw.len() {
        out.push_str(&field.value[start..]);
    }
    out.push('\'');
}

fn build_pg_copy_sql(target_table: &str, header_cols: &[String], delim: u8) -> String {
    let q_tbl = quote_ident(Dialect::Postgres, target_table);
    let delim_lit = match delim {
        b'\t' => "E'\\t'".to_string(),
        b'\'' => "''''".to_string(),
        b'\\' => "E'\\\\'".to_string(),
        b => format!("'{}'", b as char),
    };
    if header_cols.is_empty() {
        format!(
            "COPY {} FROM STDIN WITH (FORMAT csv, DELIMITER {}, NULL '', QUOTE '\"', ESCAPE '\"')",
            q_tbl, delim_lit
        )
    } else {
        let cols = header_cols
            .iter()
            .map(|c| quote_ident(Dialect::Postgres, c.trim()))
            .collect::<Vec<_>>()
            .join(", ");
        format!(
            "COPY {} ({}) FROM STDIN WITH (FORMAT csv, DELIMITER {}, NULL '', QUOTE '\"', ESCAPE '\"')",
            q_tbl, cols, delim_lit
        )
    }
}

fn append_pg_csv_record(fields: &[CsvField], delim: u8, empty_as_null: bool, out: &mut Vec<u8>) {
    for (idx, f) in fields.iter().enumerate() {
        if idx > 0 {
            out.push(delim);
        }
        if !f.quoted && empty_as_null {
            let trimmed = f.value.trim();
            if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("NULL") {
                continue;
            }
        }
        let bytes = f.value.as_bytes();
        // Empty string MUST be quoted as "" so PG COPY with NULL '' keeps it as '' instead of NULL.
        // Quoted "NULL" also stays quoted so fallback re-parsing with empty_as_null preserves 'NULL'.
        let needs_quote = bytes.is_empty()
            || (f.quoted && empty_as_null && f.value.trim().eq_ignore_ascii_case("NULL"))
            || memchr::memchr3(delim, b'\n', b'\r', bytes).is_some()
            || memchr::memchr(b'"', bytes).is_some();
        if !needs_quote {
            if memchr::memchr(0, bytes).is_none() {
                out.extend_from_slice(bytes);
            } else {
                for &b in bytes {
                    if b != 0 {
                        out.push(b);
                    }
                }
            }
        } else {
            out.push(b'"');
            let mut start = 0usize;
            while let Some(rel) = memchr::memchr2(b'"', 0, &bytes[start..]) {
                let pos = start + rel;
                if pos > start {
                    out.extend_from_slice(&bytes[start..pos]);
                }
                if bytes[pos] == b'"' {
                    out.extend_from_slice(b"\"\"");
                }
                start = pos + 1;
            }
            if start < bytes.len() {
                out.extend_from_slice(&bytes[start..]);
            }
            out.push(b'"');
        }
    }
    out.push(b'\n');
}

fn format_csv_row_tuple(
    dialect: Dialect,
    fields: &[CsvField],
    empty_as_null: bool,
    out: &mut String,
) {
    out.push('(');
    for (idx, f) in fields.iter().enumerate() {
        if idx > 0 {
            out.push_str(", ");
        }
        write_csv_cell(dialect, f, empty_as_null, out);
    }
    out.push(')');
}

fn detect_csv_delimiter(sample: &[u8]) -> u8 {
    let candidates = [b',', b';', b'\t', b'|'];
    let mut best = b',';
    let mut best_score = 0usize;
    for &delim in &candidates {
        let mut cursor = std::io::Cursor::new(sample);
        let mut offset = 0u64;
        let mut strip_bom = true;
        let mut counts = Vec::new();
        for i in 0..6 {
            match read_csv_record(&mut cursor, delim, &mut offset, &mut strip_bom, i + 1) {
                Ok(Some(rec)) => counts.push(rec.fields.len()),
                Ok(None) => break,
                Err(_) => break,
            }
        }
        if let Some(&first) = counts.first() {
            if first >= 2 && counts.iter().all(|&c| c == first) {
                let score = first * 10 + counts.len();
                if score > best_score {
                    best_score = score;
                    best = delim;
                }
            }
        }
    }
    best
}

pub fn preview_csv(path: &str, delimiter_override: Option<&str>) -> Result<CsvPreview, String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("Gagal membaca file: {}", e))?;
    let file_size = meta.len();

    let mut f = std::fs::File::open(path).map_err(|e| format!("Gagal membuka file: {}", e))?;
    let mut magic = [0u8; 2];
    let n = f.read(&mut magic).unwrap_or(0);
    f.seek(SeekFrom::Start(0))
        .map_err(|e| format!("Gagal membaca file: {}", e))?;
    let is_gzip = n == 2 && magic == [0x1f, 0x8b];

    let mut sample = vec![0u8; CSV_PREVIEW_MAX_BYTES];
    let mut got = 0usize;
    if is_gzip {
        let mut gz = flate2::read::MultiGzDecoder::new(BufReader::new(f));
        while got < CSV_PREVIEW_MAX_BYTES {
            match gz.read(&mut sample[got..]) {
                Ok(0) => break,
                Ok(k) => got += k,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(format!("Gagal membaca gzip CSV: {}", e)),
            }
        }
    } else {
        while got < CSV_PREVIEW_MAX_BYTES {
            match f.read(&mut sample[got..]) {
                Ok(0) => break,
                Ok(k) => got += k,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(format!("Gagal membaca file CSV: {}", e)),
            }
        }
    }
    sample.truncate(got);

    // If truncated at max bytes, trim back to the last newline so a partial trailing line
    // doesn't produce a false unclosed-quote error during preview.
    if got == CSV_PREVIEW_MAX_BYTES {
        if let Some(pos) = sample.iter().rposition(|&b| b == b'\n') {
            sample.truncate(pos + 1);
        }
    }

    let delim = match delimiter_override.filter(|s| !s.is_empty() && *s != "auto") {
        Some(s) => parse_delimiter_byte(Some(s))?,
        None => detect_csv_delimiter(&sample),
    };

    let mut cursor = std::io::Cursor::new(&sample);
    let mut offset = 0u64;
    let mut strip_bom = true;
    let first = read_csv_record(&mut cursor, delim, &mut offset, &mut strip_bom, 1)?;
    let headers = first
        .map(|r| r.fields.into_iter().map(|f| f.value).collect::<Vec<_>>())
        .unwrap_or_default();

    let mut sample_rows = Vec::with_capacity(CSV_PREVIEW_SAMPLE_ROWS);
    for i in 0..CSV_PREVIEW_SAMPLE_ROWS {
        match read_csv_record(&mut cursor, delim, &mut offset, &mut strip_bom, (i + 2) as u64) {
            Ok(Some(rec)) => sample_rows.push(rec.fields.into_iter().map(|f| f.value).collect()),
            Ok(None) => break,
            Err(_) => break,
        }
    }

    Ok(CsvPreview {
        file_size,
        delimiter: delimiter_to_string(delim),
        headers,
        sample_rows,
        is_gzip,
    })
}

struct PgCopyMeta {
    copy_sql: String,
    insert_prefix: String,
    delim: u8,
    empty_as_null: bool,
}

struct PgCopyChunk {
    data: Vec<u8>,
    row_count: u64,
    start_row_num: u64,
    end_offset: u64,
}

struct CsvBatch {
    sql: String,
    /// Populated only when `skip_errors` is true so failing batches slice row tuples lazily.
    insert_prefix: String,
    row_ranges: Vec<(u64, usize, usize)>,
    row_count: u64,
    end_offset: u64,
}

enum CsvReaderMsg {
    Batch(CsvBatch),
    PgCopy(PgCopyChunk),
    SkippedRow { row_num: u64, err: String, snippet: String },
    Eof,
    Err(String),
}

fn open_csv_file_at(
    path: &str,
    pos: Arc<AtomicU64>,
) -> Result<(Box<dyn BufRead + Send>, bool), String> {
    let mut f = std::fs::File::open(path).map_err(|e| format!("Gagal membuka file: {}", e))?;
    let mut magic = [0u8; 2];
    let n = f.read(&mut magic).unwrap_or(0);
    f.seek(SeekFrom::Start(0))
        .map_err(|e| format!("Gagal membaca file: {}", e))?;
    let is_gzip = n == 2 && magic == [0x1f, 0x8b];
    let counted = CountingRead { inner: f, pos };
    if is_gzip {
        let gz = flate2::read::MultiGzDecoder::new(BufReader::with_capacity(
            READ_BUF_BYTES,
            counted,
        ));
        Ok((Box::new(BufReader::with_capacity(READ_BUF_BYTES, gz)), true))
    } else {
        Ok((Box::new(BufReader::with_capacity(READ_BUF_BYTES, counted)), false))
    }
}

fn spawn_csv_reader(
    req: &DbImportRequest,
    start_offset: u64,
    dialect: Dialect,
    skip_errors: bool,
    bulk_load: bool,
    batch_max_bytes: usize,
    use_pg_copy: bool,
    pos: Arc<AtomicU64>,
) -> Result<(mpsc::Receiver<CsvReaderMsg>, Option<PgCopyMeta>), String> {
    let target_table = req
        .target_table
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Tabel tujuan CSV belum dipilih".to_string())?
        .to_string();
    let delim = parse_delimiter_byte(req.csv_delimiter.as_deref())?;
    let has_header = req.csv_has_header.unwrap_or(true);
    let default_rows = if bulk_load {
        CSV_BULK_DEFAULT_BATCH_ROWS
    } else {
        CSV_DEFAULT_BATCH_ROWS
    };
    let batch_rows = req
        .csv_batch_rows
        .unwrap_or(default_rows)
        .clamp(100, 10_000);
    let empty_as_null = req.csv_empty_as_null.unwrap_or(true);
    let path = req.file_path.clone();

    // Open synchronously so file errors surface immediately.
    let (mut reader, is_gzip) = open_csv_file_at(&path, pos.clone())?;
    let mut header_offset = 0u64;
    let mut header_strip_bom = true;
    let header_cols: Vec<String> = if has_header {
        match read_csv_record(&mut reader, delim, &mut header_offset, &mut header_strip_bom, 1) {
            Ok(Some(rec)) => {
                let cols: Vec<String> = rec.fields.into_iter().map(|f| f.value).collect();
                if cols.is_empty() || cols.iter().any(|c| c.trim().is_empty()) {
                    return Err("CSV tidak valid: header kolom tidak boleh kosong".to_string());
                }
                cols
            }
            Ok(None) => return Err("CSV tidak berisi header atau data".to_string()),
            Err(e) => return Err(e),
        }
    } else {
        Vec::new()
    };

    let q_tbl = quote_ident(dialect, &target_table);
    let insert_prefix = if header_cols.is_empty() {
        format!("INSERT INTO {} VALUES ", q_tbl)
    } else {
        let col_list = header_cols
            .iter()
            .map(|c| quote_ident(dialect, c.trim()))
            .collect::<Vec<_>>()
            .join(", ");
        format!("INSERT INTO {} ({}) VALUES ", q_tbl, col_list)
    };

    let pg_copy_meta = if use_pg_copy {
        Some(PgCopyMeta {
            copy_sql: build_pg_copy_sql(&target_table, &header_cols, delim),
            insert_prefix: insert_prefix.clone(),
            delim,
            empty_as_null,
        })
    } else {
        None
    };

    let (tx, rx) = mpsc::channel::<CsvReaderMsg>(CSV_CHANNEL_BATCHES);
    let expected_cols = header_cols.len();
    let copy_chunk_bytes = if skip_errors {
        PG_COPY_SKIP_CHUNK_BYTES
    } else {
        PG_COPY_CHUNK_BYTES
    };
    let copy_chunk_rows = if skip_errors {
        PG_COPY_SKIP_CHUNK_ROWS
    } else {
        PG_COPY_CHUNK_ROWS
    };

    std::thread::spawn(move || {
        let mut offset = header_offset;
        let mut strip_bom = header_strip_bom;

        // Fast-forward to `start_offset` on resume.
        if start_offset > offset {
            if !is_gzip {
                if let Ok(mut f) = std::fs::File::open(&path) {
                    if f.seek(SeekFrom::Start(start_offset)).is_ok() {
                        pos.store(start_offset, Ordering::Relaxed);
                        let counted = CountingRead { inner: f, pos: pos.clone() };
                        reader = Box::new(BufReader::with_capacity(READ_BUF_BYTES, counted));
                        offset = start_offset;
                        strip_bom = false;
                    }
                }
            }
            if offset < start_offset {
                let mut skipped = 0u64;
                let need = start_offset - offset;
                while skipped < need {
                    let avail = match reader.fill_buf() {
                        Ok(b) => b.len(),
                        Err(e) => {
                            let _ = tx.blocking_send(CsvReaderMsg::Err(format!(
                                "Gagal membaca file CSV: {}",
                                e
                            )));
                            return;
                        }
                    };
                    if avail == 0 {
                        break;
                    }
                    let take = (avail as u64).min(need - skipped) as usize;
                    reader.consume(take);
                    skipped += take as u64;
                    offset += take as u64;
                }
                strip_bom = false;
            }
        }

        let mut sql_buf = String::with_capacity(if use_pg_copy { 0 } else { batch_max_bytes + 4096 });
        let mut row_ranges: Vec<(u64, usize, usize)> = Vec::new();
        let mut copy_buf: Vec<u8> = Vec::with_capacity(if use_pg_copy { copy_chunk_bytes + 4096 } else { 0 });
        let mut pending_skips: Vec<(u64, String, String)> = Vec::new();
        let mut rows_in_batch = 0u64;
        let mut chunk_start_row = 0u64;
        let mut last_end = offset;
        let mut row_num = if has_header { 1u64 } else { 0u64 };

        let flush_pending_skips = |pending_skips: &mut Vec<(u64, String, String)>| -> bool {
            for (rn, err, snippet) in pending_skips.drain(..) {
                if tx
                    .blocking_send(CsvReaderMsg::SkippedRow {
                        row_num: rn,
                        err,
                        snippet,
                    })
                    .is_err()
                {
                    return false;
                }
            }
            true
        };

        let flush_sql = |sql_buf: &mut String,
                         row_ranges: &mut Vec<(u64, usize, usize)>,
                         pending_skips: &mut Vec<(u64, String, String)>,
                         rows_in_batch: &mut u64,
                         last_end: u64|
         -> bool {
            if *rows_in_batch > 0 {
                let sql = std::mem::replace(
                    sql_buf,
                    String::with_capacity(batch_max_bytes + 4096),
                );
                let ranges = std::mem::take(row_ranges);
                let rc = *rows_in_batch;
                *rows_in_batch = 0;
                if tx
                    .blocking_send(CsvReaderMsg::Batch(CsvBatch {
                        sql,
                        insert_prefix: if skip_errors {
                            insert_prefix.clone()
                        } else {
                            String::new()
                        },
                        row_ranges: ranges,
                        row_count: rc,
                        end_offset: last_end,
                    }))
                    .is_err()
                {
                    return false;
                }
            }
            flush_pending_skips(pending_skips)
        };

        let flush_copy = |copy_buf: &mut Vec<u8>,
                          pending_skips: &mut Vec<(u64, String, String)>,
                          rows_in_batch: &mut u64,
                          chunk_start_row: &mut u64,
                          last_end: u64|
         -> bool {
            if *rows_in_batch > 0 {
                let data = std::mem::replace(copy_buf, Vec::with_capacity(copy_chunk_bytes + 4096));
                let rc = *rows_in_batch;
                let sr = *chunk_start_row;
                *rows_in_batch = 0;
                *chunk_start_row = 0;
                if tx
                    .blocking_send(CsvReaderMsg::PgCopy(PgCopyChunk {
                        data,
                        row_count: rc,
                        start_row_num: sr,
                        end_offset: last_end,
                    }))
                    .is_err()
                {
                    return false;
                }
            }
            flush_pending_skips(pending_skips)
        };

        loop {
            let rec = match read_csv_record(&mut reader, delim, &mut offset, &mut strip_bom, row_num + 1) {
                Ok(Some(r)) => r,
                Ok(None) => break,
                Err(e) => {
                    if use_pg_copy {
                        let _ = flush_copy(&mut copy_buf, &mut pending_skips, &mut rows_in_batch, &mut chunk_start_row, last_end);
                    } else {
                        let _ = flush_sql(&mut sql_buf, &mut row_ranges, &mut pending_skips, &mut rows_in_batch, last_end);
                    }
                    let _ = tx.blocking_send(CsvReaderMsg::Err(e));
                    return;
                }
            };
            row_num += 1;

            if expected_cols > 0 && rec.fields.len() != expected_cols {
                let msg = format!(
                    "Jumlah kolom baris #{} ({}) tidak sama dengan header ({})",
                    row_num,
                    rec.fields.len(),
                    expected_cols
                );
                if skip_errors {
                    let snippet = rec
                        .fields
                        .iter()
                        .take(5)
                        .map(|f| f.value.as_str())
                        .collect::<Vec<_>>()
                        .join(",");
                    pending_skips.push((row_num, msg, snippet));
                    last_end = rec.end_offset;
                    if pending_skips.len() >= 128 && !flush_pending_skips(&mut pending_skips) {
                        return;
                    }
                    continue;
                } else {
                    if use_pg_copy {
                        let _ = flush_copy(&mut copy_buf, &mut pending_skips, &mut rows_in_batch, &mut chunk_start_row, last_end);
                    } else {
                        let _ = flush_sql(&mut sql_buf, &mut row_ranges, &mut pending_skips, &mut rows_in_batch, last_end);
                    }
                    let _ = tx.blocking_send(CsvReaderMsg::Err(msg));
                    return;
                }
            }

            if use_pg_copy {
                if rows_in_batch == 0 {
                    chunk_start_row = row_num;
                }
                append_pg_csv_record(&rec.fields, delim, empty_as_null, &mut copy_buf);
                rows_in_batch += 1;
                last_end = rec.end_offset;
                if rows_in_batch >= copy_chunk_rows || copy_buf.len() >= copy_chunk_bytes {
                    if !flush_copy(&mut copy_buf, &mut pending_skips, &mut rows_in_batch, &mut chunk_start_row, last_end) {
                        return;
                    }
                }
            } else {
                if rows_in_batch == 0 {
                    sql_buf.push_str(&insert_prefix);
                } else {
                    sql_buf.push_str(", ");
                }
                let tup_start = sql_buf.len();
                format_csv_row_tuple(dialect, &rec.fields, empty_as_null, &mut sql_buf);
                let tup_end = sql_buf.len();
                if skip_errors {
                    row_ranges.push((row_num, tup_start, tup_end));
                }
                rows_in_batch += 1;
                last_end = rec.end_offset;

                if rows_in_batch as usize >= batch_rows || sql_buf.len() >= batch_max_bytes {
                    if !flush_sql(&mut sql_buf, &mut row_ranges, &mut pending_skips, &mut rows_in_batch, last_end) {
                        return;
                    }
                }
            }
        }

        let ok = if use_pg_copy {
            flush_copy(&mut copy_buf, &mut pending_skips, &mut rows_in_batch, &mut chunk_start_row, last_end)
        } else {
            flush_sql(&mut sql_buf, &mut row_ranges, &mut pending_skips, &mut rows_in_batch, last_end)
        };
        if ok {
            let _ = tx.blocking_send(CsvReaderMsg::Eof);
        }
    });

    Ok((rx, pg_copy_meta))
}

async fn replay_pg_copy_chunk_rows(
    ex: &mut Exec<'_>,
    chunk: &PgCopyChunk,
    meta: &PgCopyMeta,
) -> Result<(), Outcome> {
    let mut cursor = std::io::Cursor::new(&chunk.data);
    let mut offset = 0u64;
    let mut strip_bom = false;
    let mut row_num = chunk.start_row_num;
    let mut one_sql = String::with_capacity(meta.insert_prefix.len() + 256);

    ex.begin().await?;
    loop {
        let rec = match read_csv_record(&mut cursor, meta.delim, &mut offset, &mut strip_bom, row_num) {
            Ok(Some(r)) => r,
            Ok(None) => break,
            Err(e) => {
                ex.prog.failed.fetch_add(1, Ordering::Relaxed);
                ex.log_skipped(row_num, "(pg copy fallback)", &e);
                row_num += 1;
                continue;
            }
        };
        one_sql.clear();
        one_sql.push_str(&meta.insert_prefix);
        format_csv_row_tuple(Dialect::Postgres, &rec.fields, meta.empty_as_null, &mut one_sql);

        let sp_ok = ex.try_savepoint("boba_row").await?;
        match ex.run(&one_sql).await? {
            Ok(n) => {
                if sp_ok {
                    ex.release_savepoint("boba_row").await?;
                }
                let affected = if n > 0 { n } else { 1 };
                ex.prog.rows.fetch_add(affected, Ordering::Relaxed);
                ex.prog.stmts.fetch_add(1, Ordering::Relaxed);
            }
            Err(row_err) => {
                if sp_ok {
                    ex.rollback_to_savepoint("boba_row").await?;
                }
                ex.prog.failed.fetch_add(1, Ordering::Relaxed);
                ex.log_skipped(row_num, &one_sql, &row_err.to_string());
            }
        }
        row_num += 1;
    }
    ex.tx.last_end = chunk.end_offset;
    ex.commit().await
}

async fn drive_csv(
    ex: &mut Exec<'_>,
    rx: &mut mpsc::Receiver<CsvReaderMsg>,
    pg_copy_meta: Option<&PgCopyMeta>,
) -> Result<(), Outcome> {
    let mut one_sql = String::new();
    loop {
        let sig = ex.stop.load(Ordering::SeqCst);
        if sig != STOP_NONE {
            if sig == STOP_PAUSE {
                ex.commit().await?;
            }
            return Err(Outcome::Stopped {
                cancel: sig == STOP_CANCEL,
                offset: ex.committed_off,
            });
        }
        let msg = match tokio::time::timeout(STOP_POLL, rx.recv()).await {
            Ok(Some(m)) => m,
            Ok(None) => {
                return Err(Outcome::Fatal {
                    msg: "Pembaca file CSV berhenti tiba-tiba".to_string(),
                    offset: ex.committed_off,
                })
            }
            Err(_) => {
                ex.prog.emit_tick(ex.committed_off, 0, false);
                continue;
            }
        };
        match msg {
            CsvReaderMsg::Eof => {
                ex.commit().await?;
                return Ok(());
            }
            CsvReaderMsg::Err(e) => {
                let _ = ex.commit().await;
                return Err(Outcome::Fatal {
                    msg: e,
                    offset: ex.committed_off,
                });
            }
            CsvReaderMsg::SkippedRow { row_num, err, snippet } => {
                ex.prog.failed.fetch_add(1, Ordering::Relaxed);
                ex.log_skipped(row_num, &snippet, &err);
            }
            CsvReaderMsg::PgCopy(chunk) => {
                let meta = pg_copy_meta.ok_or_else(|| Outcome::Fatal {
                    msg: "Konfigurasi COPY PostgreSQL tidak tersedia".to_string(),
                    offset: ex.committed_off,
                })?;
                ex.commit().await?;
                ex.begin().await?;
                match ex.exec_pg_copy_chunk(&meta.copy_sql, &chunk.data).await? {
                    Ok(n) => {
                        let affected = if n > 0 { n } else { chunk.row_count };
                        ex.prog.rows.fetch_add(affected, Ordering::Relaxed);
                        ex.prog.stmts.fetch_add(1, Ordering::Relaxed);
                        ex.tx.last_end = chunk.end_offset;
                        ex.commit().await?;
                    }
                    Err(e) => {
                        ex.rollback_quiet().await;
                        if ex.skip_errors {
                            replay_pg_copy_chunk_rows(ex, &chunk, meta).await?;
                        } else {
                            let msg = format!(
                                "COPY PostgreSQL ({} baris) gagal: {}",
                                chunk.row_count, e
                            );
                            return Err(Outcome::SqlError {
                                msg,
                                offset: ex.committed_off,
                            });
                        }
                    }
                }
                ex.prog.emit_tick(ex.committed_off, 0, false);
            }
            CsvReaderMsg::Batch(batch) => {
                ex.begin().await?;
                let sp_ok = if ex.skip_errors {
                    ex.try_savepoint("boba_batch").await?
                } else {
                    false
                };
                if ex.skip_errors && !sp_ok {
                    // Flush earlier successful batches so a rollback on this batch cannot erase them.
                    ex.commit().await?;
                    ex.begin().await?;
                }
                match ex.run(&batch.sql).await? {
                    Ok(n) => {
                        if sp_ok {
                            ex.release_savepoint("boba_batch").await?;
                        }
                        let affected = if n > 0 { n } else { batch.row_count };
                        ex.prog.rows.fetch_add(affected, Ordering::Relaxed);
                        ex.prog.stmts.fetch_add(1, Ordering::Relaxed);
                        ex.tx.last_end = batch.end_offset;
                        ex.tx.bytes += batch.sql.len();
                        ex.tx.batches += 1;
                        if ex.tx.bytes >= ex.commit_every_bytes
                            || ex.tx.batches >= ex.commit_every_batches
                        {
                            ex.commit().await?;
                        }
                    }
                    Err(e) => {
                        if sp_ok {
                            ex.rollback_to_savepoint("boba_batch").await?;
                        } else {
                            ex.rollback_quiet().await;
                        }
                        if ex.skip_errors && !batch.row_ranges.is_empty() {
                            ex.begin().await?;
                            for &(row_num, tup_start, tup_end) in &batch.row_ranges {
                                one_sql.clear();
                                one_sql.push_str(&batch.insert_prefix);
                                one_sql.push_str(&batch.sql[tup_start..tup_end]);
                                let row_sp = if ex.dialect == Dialect::Postgres {
                                    ex.try_savepoint("boba_row").await?
                                } else {
                                    false
                                };
                                match ex.run(&one_sql).await? {
                                    Ok(n) => {
                                        if row_sp {
                                            ex.release_savepoint("boba_row").await?;
                                        }
                                        let affected = if n > 0 { n } else { 1 };
                                        ex.prog.rows.fetch_add(affected, Ordering::Relaxed);
                                        ex.prog.stmts.fetch_add(1, Ordering::Relaxed);
                                    }
                                    Err(row_err) => {
                                        if is_mysql_tx_rollback_err(ex.dialect, &row_err) {
                                            ex.rollback_quiet().await;
                                            return Err(Outcome::ConnError {
                                                msg: format!(
                                                    "MySQL rollback otomatis (deadlock/lock timeout) pada baris #{}: {}",
                                                    row_num, row_err
                                                ),
                                                offset: ex.committed_off,
                                            });
                                        }
                                        if row_sp {
                                            ex.rollback_to_savepoint("boba_row").await?;
                                        }
                                        ex.prog.failed.fetch_add(1, Ordering::Relaxed);
                                        ex.log_skipped(row_num, &one_sql, &row_err.to_string());
                                    }
                                }
                            }
                            ex.tx.last_end = batch.end_offset;
                            ex.tx.bytes += batch.sql.len();
                            ex.tx.batches += 1;
                            if ex.tx.bytes >= ex.commit_every_bytes
                                || ex.tx.batches >= ex.commit_every_batches
                            {
                                ex.commit().await?;
                            }
                        } else {
                            let msg = format!(
                                "Batch CSV ({} baris) gagal: {} | {}",
                                batch.row_count,
                                e,
                                preview(&batch.sql)
                            );
                            return Err(Outcome::SqlError {
                                msg,
                                offset: ex.committed_off,
                            });
                        }
                    }
                }
                ex.prog.emit_tick(ex.committed_off, 0, false);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn split(sql: &str, d: Dialect) -> Vec<(String, u64)> {
        let mut out = Vec::new();
        split_stream(Cursor::new(sql.as_bytes().to_vec()), 0, d, |s, o| {
            out.push((s, o));
            true
        })
        .unwrap();
        out
    }

    #[test]
    fn splits_quotes_comments_and_escapes() {
        let sql = "-- it's a comment;\nINSERT INTO t VALUES ('a;b', 'it''s', 'x\\';y');\n/* c; */ SELECT 1;\n# hash ' comment\nSELECT `a;b`;";
        let r = split(sql, Dialect::MySql);
        assert_eq!(r.len(), 3, "{:?}", r);
        assert!(r[0].0.contains("'x\\';y'"));
        assert!(r[1].0.ends_with("SELECT 1"));
        assert!(r[2].0.ends_with("SELECT `a;b`"));
    }

    #[test]
    fn postgres_dollar_quotes_and_no_backslash_escape() {
        let sql = "CREATE FUNCTION f() RETURNS int AS $$ BEGIN RETURN 1; END; $$ LANGUAGE plpgsql;\nINSERT INTO t VALUES ('a\\');\nSELECT $1;";
        let r = split(sql, Dialect::Postgres);
        assert_eq!(r.len(), 3, "{:?}", r);
        assert!(r[0].0.contains("RETURN 1; END;"));
    }

    #[test]
    fn comment_only_chunks_are_skipped_and_offsets_are_exact() {
        let sql = "-- header\n/* only comment */;\nSELECT 1;\n-- trailing";
        let r = split(sql, Dialect::Sqlite);
        assert_eq!(r.len(), 1, "{:?}", r);
        let end = r[0].1 as usize;
        assert_eq!(&sql[..end], "-- header\n/* only comment */;\nSELECT 1;");
    }

    #[test]
    fn conditional_comment_is_executable_content() {
        let r = split("/*!40101 SET NAMES utf8 */;\nSELECT 1", Dialect::MySql);
        assert_eq!(r.len(), 2, "{:?}", r);
    }

    #[test]
    fn resume_offset_continues_cleanly() {
        let sql = "SELECT 1;\nSELECT 2;\nSELECT 3;";
        let first = split(sql, Dialect::Sqlite);
        let off = first[0].1 as usize;
        let mut out = Vec::new();
        split_stream(Cursor::new(sql.as_bytes()[off..].to_vec()), off as u64, Dialect::Sqlite, |s, o| {
            out.push((s, o));
            true
        })
        .unwrap();
        assert_eq!(out.len(), 2);
        assert_eq!(out[1].1 as usize, sql.len());
    }

    fn tmp(name: &str) -> std::path::PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!("boba_import_{}_{}", std::process::id(), name));
        p
    }

    async fn run_sqlite(db: &std::path::Path, file: &std::path::Path, start: u64, on_error: &str, stop: Arc<AtomicU8>) -> Vec<DbImportProgressEvent> {
        let cfg = DbConnectionConfig {
            id: "t".into(),
            name: "t".into(),
            engine: "sqlite".into(),
            host: None,
            port: None,
            username: None,
            password: None,
            database: None,
            ssl: None,
            sqlite_path: Some(db.to_string_lossy().to_string()),
            is_remote_sqlite: None,
            ssh_tunnel_enabled: None,
            ssh_session_id: None,
            folder_id: None,
            color: None,
        };
        let resolver: ConfigResolver = Arc::new(move |_| {
            let c = cfg.clone();
            Box::pin(async move { Ok(c) })
        });
        let events = Arc::new(Mutex::new(Vec::new()));
        let ev2 = events.clone();
        let cb: ImportCallback = Arc::new(move |e| ev2.lock().push(e));
        let req = DbImportRequest {
            import_id: format!("t{}", start),
            selected_db: None,
            file_path: file.to_string_lossy().to_string(),
            start_offset: Some(start),
            disable_fk_checks: false,
            on_error: Some(on_error.to_string()),
            mode: None,
            target_table: None,
            csv_delimiter: None,
            csv_has_header: None,
            csv_batch_rows: None,
            csv_empty_as_null: None,
            bulk_load: None,
            parallel_workers: None,
        };
        run_import(resolver, req, stop, cb).await;
        let v = events.lock().clone();
        v
    }

    #[tokio::test]
    async fn imports_sqlite_file_with_batching_and_skip() {
        let db = tmp("a.db");
        let file = tmp("a.sql");
        let _ = std::fs::remove_file(&db);
        std::fs::File::create(&db).unwrap();
        let mut sql = String::from("CREATE TABLE t (id INTEGER PRIMARY KEY, v TEXT);\n");
        for i in 0..2000 {
            sql.push_str(&format!("INSERT INTO t (id, v) VALUES ({}, 'row;{}');\n", i, i));
        }
        sql.push_str("INSERT INTO t (id, v) VALUES (5, 'dup');\n");
        sql.push_str("INSERT INTO t (id, v) VALUES (9999, 'last');\n");
        std::fs::write(&file, &sql).unwrap();

        // stop mode: fails on duplicate and reports a resumable offset
        let ev = run_sqlite(&db, &file, 0, "stop", Arc::new(AtomicU8::new(STOP_NONE))).await;
        let last = ev.last().unwrap();
        assert_eq!(last.status, "error", "{}", last.message);
        assert!(last.can_resume);

        // skip mode on a fresh db: everything but the duplicate loads
        let _ = std::fs::remove_file(&db);
        std::fs::File::create(&db).unwrap();
        let ev = run_sqlite(&db, &file, 0, "skip", Arc::new(AtomicU8::new(STOP_NONE))).await;
        let last = ev.last().unwrap();
        assert_eq!(last.status, "completed", "{}", last.message);
        assert_eq!(last.statements_failed, 1);
        assert_eq!(last.statements_done, 2002); // CREATE + 2000 inserts + 1 last insert

        let pool = sqlx::SqlitePool::connect(&format!("sqlite://{}", db.to_string_lossy()))
            .await
            .unwrap();
        let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM t").fetch_one(&pool).await.unwrap();
        assert_eq!(n, 2001);
        pool.close().await;
        let _ = std::fs::remove_file(&db);
        let _ = std::fs::remove_file(&file);
        let _ = std::fs::remove_file(format!("{}.import-errors.log", file.to_string_lossy()));
    }

    #[tokio::test]
    async fn pre_cancelled_import_does_nothing() {
        let db = tmp("b.db");
        let file = tmp("b.sql");
        let _ = std::fs::remove_file(&db);
        std::fs::File::create(&db).unwrap();
        std::fs::write(&file, "CREATE TABLE t (id INTEGER);\n").unwrap();
        let ev = run_sqlite(&db, &file, 0, "stop", Arc::new(AtomicU8::new(STOP_CANCEL))).await;
        assert_eq!(ev.last().unwrap().status, "cancelled");
        let _ = std::fs::remove_file(&db);
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn csv_preview_detects_semicolon_and_handles_quotes() {
        let file = tmp("prev.csv");
        std::fs::write(
            &file,
            "\u{feff}id;code;note\r\n1;00123;\"hello; \"\"world\"\"\nline2\"\r\n2;;NULL\r\n",
        )
        .unwrap();
        let p = preview_csv(&file.to_string_lossy(), None).unwrap();
        assert_eq!(p.delimiter, ";");
        assert_eq!(p.headers, vec!["id", "code", "note"]);
        assert_eq!(p.sample_rows.len(), 2);
        assert_eq!(p.sample_rows[0][1], "00123");
        assert_eq!(p.sample_rows[0][2], "hello; \"world\"\nline2");
        assert_eq!(p.sample_rows[1][1], "");
        let _ = std::fs::remove_file(&file);
    }

    #[tokio::test]
    async fn imports_csv_with_leading_zeros_nulls_and_skip() {
        let db = tmp("c.db");
        let file = tmp("c.csv");
        let _ = std::fs::remove_file(&db);
        let pool = sqlx::SqlitePool::connect(&format!("sqlite://{}?mode=rwc", db.to_string_lossy()))
            .await
            .unwrap();
        sqlx::raw_sql("CREATE TABLE items (id INTEGER PRIMARY KEY, code TEXT, note TEXT);")
            .execute(&pool)
            .await
            .unwrap();

        let csv = concat!(
            "id,code,note\n",
            "1,00123,\"quoted, \"\"val\"\"\"\n",
            "2,,NULL\n",
            "3,\"\",\"NULL\"\n",
            "1,99999,dup_id\n",
            "4,00004\n",
            "5,00005,ok\n"
        );
        std::fs::write(&file, csv).unwrap();

        let cfg = DbConnectionConfig {
            id: "t".into(),
            name: "t".into(),
            engine: "sqlite".into(),
            host: None,
            port: None,
            username: None,
            password: None,
            database: None,
            ssl: None,
            sqlite_path: Some(db.to_string_lossy().to_string()),
            is_remote_sqlite: None,
            ssh_tunnel_enabled: None,
            ssh_session_id: None,
            folder_id: None,
            color: None,
        };
        let resolver: ConfigResolver = Arc::new(move |_| {
            let c = cfg.clone();
            Box::pin(async move { Ok(c) })
        });
        let events = Arc::new(Mutex::new(Vec::new()));
        let ev2 = events.clone();
        let cb: ImportCallback = Arc::new(move |e| ev2.lock().push(e));
        let req = DbImportRequest {
            import_id: "csv1".into(),
            selected_db: None,
            file_path: file.to_string_lossy().to_string(),
            start_offset: Some(0),
            disable_fk_checks: false,
            on_error: Some("skip".into()),
            mode: Some("csv".into()),
            target_table: Some("items".into()),
            csv_delimiter: Some(",".into()),
            csv_has_header: Some(true),
            csv_batch_rows: Some(100),
            csv_empty_as_null: Some(true),
            bulk_load: None,
            parallel_workers: None,
        };
        run_import(resolver, req, Arc::new(AtomicU8::new(STOP_NONE)), cb).await;
        let last = events.lock().last().cloned().unwrap();
        assert_eq!(last.status, "completed", "{}", last.message);
        // 1 duplicate PK row + 1 wrong column count row
        assert_eq!(last.statements_failed, 2, "{}", last.message);
        assert_eq!(last.rows_affected, 4, "{}", last.message);

        let rows: Vec<(i64, Option<String>, Option<String>)> =
            sqlx::query_as("SELECT id, code, note FROM items ORDER BY id")
                .fetch_all(&pool)
                .await
                .unwrap();
        assert_eq!(
            rows,
            vec![
                (1, Some("00123".into()), Some("quoted, \"val\"".into())),
                (2, None, None),
                (3, Some("".into()), Some("NULL".into())),
                (5, Some("00005".into()), Some("ok".into())),
            ]
        );
        pool.close().await;
        let _ = std::fs::remove_file(&db);
        let _ = std::fs::remove_file(&file);
        let _ = std::fs::remove_file(format!("{}.import-errors.log", file.to_string_lossy()));
    }

    #[test]
    fn pg_copy_sql_and_csv_roundtrip_preserve_nulls_and_quotes() {
        assert_eq!(
            build_pg_copy_sql("public_items", &["id".into(), "note".into()], b','),
            "COPY \"public_items\" (\"id\", \"note\") FROM STDIN WITH (FORMAT csv, DELIMITER ',', NULL '', QUOTE '\"', ESCAPE '\"')"
        );
        assert_eq!(
            build_pg_copy_sql("items", &[], b'\t'),
            "COPY \"items\" FROM STDIN WITH (FORMAT csv, DELIMITER E'\\t', NULL '', QUOTE '\"', ESCAPE '\"')"
        );
        assert_eq!(
            build_pg_copy_sql("items", &["a".into()], b'\''),
            "COPY \"items\" (\"a\") FROM STDIN WITH (FORMAT csv, DELIMITER '''', NULL '', QUOTE '\"', ESCAPE '\"')"
        );

        let fields = vec![
            CsvField { value: "00123".into(), quoted: false },
            CsvField { value: "".into(), quoted: false },
            CsvField { value: "NULL".into(), quoted: false },
            CsvField { value: "".into(), quoted: true },
            CsvField { value: "NULL".into(), quoted: true },
            CsvField { value: "a, \"b\"\nc\0".into(), quoted: true },
        ];

        // empty_as_null = true
        let mut out = Vec::new();
        append_pg_csv_record(&fields, b',', true, &mut out);
        assert_eq!(
            String::from_utf8(out.clone()).unwrap(),
            "00123,,,\"\",\"NULL\",\"a, \"\"b\"\"\nc\"\n"
        );
        let mut cur = Cursor::new(out);
        let mut off = 0u64;
        let mut bom = false;
        let parsed = read_csv_record(&mut cur, b',', &mut off, &mut bom, 1)
            .unwrap()
            .unwrap();
        assert_eq!(parsed.fields.len(), 6);
        assert_eq!(parsed.fields[1].value, "");
        assert!(!parsed.fields[1].quoted);
        assert_eq!(parsed.fields[2].value, "");
        assert!(!parsed.fields[2].quoted);
        assert_eq!(parsed.fields[3].value, "");
        assert!(parsed.fields[3].quoted);
        assert_eq!(parsed.fields[4].value, "NULL");
        assert!(parsed.fields[4].quoted);
        assert_eq!(parsed.fields[5].value, "a, \"b\"\nc");

        // empty_as_null = false: NULL '' only treats empty unquoted field as NULL, so unquoted NULL is literal 'NULL'.
        let mut out2 = Vec::new();
        append_pg_csv_record(&fields, b',', false, &mut out2);
        assert_eq!(
            String::from_utf8(out2).unwrap(),
            "00123,\"\",NULL,\"\",NULL,\"a, \"\"b\"\"\nc\"\n"
        );
    }

    #[tokio::test]
    async fn imports_sql_resume_with_seek_and_bulk_load_pragmas() {
        let db = tmp("seek.db");
        let file = tmp("seek.sql");
        let _ = std::fs::remove_file(&db);
        std::fs::File::create(&db).unwrap();

        let sql = "CREATE TABLE t (id INTEGER PRIMARY KEY, v TEXT);\nINSERT INTO t VALUES (1, 'a');\nINSERT INTO t VALUES (2, 'b');\nINSERT INTO t VALUES (3, 'c');\n";
        std::fs::write(&file, sql).unwrap();
        let stmts = split(sql, Dialect::Sqlite);
        let resume_off = stmts[1].1;

        // Seed schema + first row so resume skips directly to row 2 via File::seek.
        let pool = sqlx::SqlitePool::connect(&format!("sqlite://{}", db.to_string_lossy()))
            .await
            .unwrap();
        sqlx::raw_sql("CREATE TABLE t (id INTEGER PRIMARY KEY, v TEXT); INSERT INTO t VALUES (1, 'a');")
            .execute(&pool)
            .await
            .unwrap();

        let cfg = DbConnectionConfig {
            id: "t".into(),
            name: "t".into(),
            engine: "sqlite".into(),
            host: None,
            port: None,
            username: None,
            password: None,
            database: None,
            ssl: None,
            sqlite_path: Some(db.to_string_lossy().to_string()),
            is_remote_sqlite: None,
            ssh_tunnel_enabled: None,
            ssh_session_id: None,
            folder_id: None,
            color: None,
        };
        let resolver: ConfigResolver = Arc::new(move |_| {
            let c = cfg.clone();
            Box::pin(async move { Ok(c) })
        });
        let events = Arc::new(Mutex::new(Vec::new()));
        let ev2 = events.clone();
        let cb: ImportCallback = Arc::new(move |e| ev2.lock().push(e));
        let req = DbImportRequest {
            import_id: "seek1".into(),
            selected_db: None,
            file_path: file.to_string_lossy().to_string(),
            start_offset: Some(resume_off),
            disable_fk_checks: false,
            on_error: Some("stop".into()),
            mode: Some("sql".into()),
            target_table: None,
            csv_delimiter: None,
            csv_has_header: None,
            csv_batch_rows: None,
            csv_empty_as_null: None,
            bulk_load: Some(true),
            parallel_workers: None,
        };
        run_import(resolver, req, Arc::new(AtomicU8::new(STOP_NONE)), cb).await;
        let last = events.lock().last().cloned().unwrap();
        assert_eq!(last.status, "completed", "{}", last.message);
        assert_eq!(last.statements_done, 2);

        let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM t").fetch_one(&pool).await.unwrap();
        assert_eq!(n, 3);
        pool.close().await;
        let _ = std::fs::remove_file(&db);
        let _ = std::fs::remove_file(&file);
    }

    #[tokio::test]
    async fn imports_csv_bulk_load_handles_blank_lines_and_lazy_skip() {
        let db = tmp("bulk_csv.db");
        let file = tmp("bulk_csv.csv");
        let _ = std::fs::remove_file(&db);
        let pool = sqlx::SqlitePool::connect(&format!("sqlite://{}?mode=rwc", db.to_string_lossy()))
            .await
            .unwrap();
        sqlx::raw_sql("CREATE TABLE items (id INTEGER PRIMARY KEY, code TEXT, note TEXT);")
            .execute(&pool)
            .await
            .unwrap();

        let csv = concat!(
            "id,code,note\r\n",
            "\r\n",
            "1,00123,\"hello \"\"csv\"\"\"\r\n",
            "\n",
            "2,,NULL\r\n",
            "1,99999,dup\r\n",
            "3,00345,ok\r\n"
        );
        std::fs::write(&file, csv).unwrap();

        let cfg = DbConnectionConfig {
            id: "t".into(),
            name: "t".into(),
            engine: "sqlite".into(),
            host: None,
            port: None,
            username: None,
            password: None,
            database: None,
            ssl: None,
            sqlite_path: Some(db.to_string_lossy().to_string()),
            is_remote_sqlite: None,
            ssh_tunnel_enabled: None,
            ssh_session_id: None,
            folder_id: None,
            color: None,
        };
        let resolver: ConfigResolver = Arc::new(move |_| {
            let c = cfg.clone();
            Box::pin(async move { Ok(c) })
        });
        let events = Arc::new(Mutex::new(Vec::new()));
        let ev2 = events.clone();
        let cb: ImportCallback = Arc::new(move |e| ev2.lock().push(e));
        let req = DbImportRequest {
            import_id: "bulk_csv1".into(),
            selected_db: None,
            file_path: file.to_string_lossy().to_string(),
            start_offset: Some(0),
            disable_fk_checks: false,
            on_error: Some("skip".into()),
            mode: Some("csv".into()),
            target_table: Some("items".into()),
            csv_delimiter: Some(",".into()),
            csv_has_header: Some(true),
            csv_batch_rows: Some(100),
            csv_empty_as_null: Some(true),
            bulk_load: Some(true),
            parallel_workers: None,
        };
        run_import(resolver, req, Arc::new(AtomicU8::new(STOP_NONE)), cb).await;
        let last = events.lock().last().cloned().unwrap();
        assert_eq!(last.status, "completed", "{}", last.message);
        assert_eq!(last.statements_failed, 1, "{}", last.message);
        assert_eq!(last.rows_affected, 3, "{}", last.message);

        pool.close().await;
        let _ = std::fs::remove_file(&db);
        let _ = std::fs::remove_file(&file);
        let _ = std::fs::remove_file(format!("{}.import-errors.log", file.to_string_lossy()));
    }

    #[test]
    fn effective_batch_max_bytes_scales_safely_with_max_packet() {
        let mb = 1024 * 1024;
        assert_eq!(effective_batch_max_bytes(4 * mb, None, true), 4 * mb);
        assert_eq!(effective_batch_max_bytes(4 * mb, Some(4 * mb), true), 3 * mb);
        assert_eq!(effective_batch_max_bytes(4 * mb, Some(16 * mb), true), 12 * mb);
        assert_eq!(effective_batch_max_bytes(4 * mb, Some(64 * mb), true), 16 * mb);
        assert_eq!(effective_batch_max_bytes(4 * mb, Some(64 * mb), false), 4 * mb);
        assert_eq!(effective_batch_max_bytes(2 * mb, Some(4 * mb), false), 2 * mb);
        assert_eq!(effective_batch_max_bytes(4 * mb, Some(512 * 1024), true), 384 * 1024);
        assert_eq!(effective_batch_max_bytes(4 * mb, Some(8 * 1024), true), 16 * 1024);
    }

    #[test]
    fn watermark_advances_only_on_contiguous_completion() {
        let mut wm = Watermark::new_with_snapshot(100, Snapshot::default());
        let s0 = wm.alloc_seq();
        let s1 = wm.alloc_seq();
        let s2 = wm.alloc_seq();
        assert_eq!(wm.mark_done(s1, 300), None);
        assert_eq!(wm.committed_off, 100);
        assert_eq!(wm.mark_done(s2, 500), None);
        assert_eq!(wm.committed_off, 100);
        assert_eq!(wm.mark_done(s0, 200), Some(500));
        assert_eq!(wm.committed_off, 500);
        wm.advance_barrier(650);
        assert_eq!(wm.committed_off, 650);
        let s3 = wm.alloc_seq();
        assert_eq!(wm.mark_done(s3, 800), Some(800));
    }

    #[test]
    fn build_parallel_sql_batch_wraps_transaction() {
        let mut buf = String::new();
        let single = vec![Stmt {
            sql: "INSERT INTO t VALUES (1)".into(),
            end_offset: 25,
        }];
        assert_eq!(fill_parallel_sql_batch(&single, &mut buf), "INSERT INTO t VALUES (1)");
        let batch = vec![
            Stmt { sql: "INSERT INTO t VALUES (1)".into(), end_offset: 25 },
            Stmt { sql: "INSERT INTO t VALUES (2)".into(), end_offset: 50 },
        ];
        assert_eq!(
            fill_parallel_sql_batch(&batch, &mut buf),
            "BEGIN;\nINSERT INTO t VALUES (1);\nINSERT INTO t VALUES (2);\nCOMMIT;\n"
        );
    }

    #[test]
    fn large_insert_statements_are_parallel_eligible() {
        let mut big = String::from("INSERT INTO t VALUES ('");
        big.push_str(&"a".repeat(2 * 1024 * 1024));
        big.push_str("')");
        assert!(is_insert_like(&big));
        assert!(!is_insert_like("CREATE TABLE t (id INT)"));
        assert!(!is_insert_like("UPDATE t SET a=1"));
        assert!(!is_insert_like("/* comment */ SET @x=1"));
        assert!(is_insert_like("/* comment */ INSERT INTO t VALUES (1)"));
    }

    #[test]
    fn scan_import_folder_filters_and_sorts_dump_files() {
        let dir = std::env::temp_dir().join(format!(
            "boba_scan_test_{}",
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("02_users.sql.gz"), b"abc").unwrap();
        std::fs::write(dir.join("01_schema.sql"), b"SELECT 1;").unwrap();
        std::fs::write(dir.join("03_dump.tar.gz"), b"tar").unwrap();
        std::fs::write(dir.join("04_backup.tgz"), b"tgz").unwrap();
        std::fs::write(dir.join("orders-raw.csv"), b"a,b\n1,2\n").unwrap();
        std::fs::write(dir.join("orders.csv.gz"), b"z").unwrap();
        std::fs::write(dir.join("dump.checkpoint.json"), b"{}").unwrap();
        std::fs::write(dir.join("bad.sql.import-errors.log"), b"err").unwrap();
        std::fs::write(dir.join("notes.txt"), b"skip").unwrap();

        let scanned = scan_import_folder(dir.to_str().unwrap()).unwrap();
        let names = scanned.iter().map(|f| f.name.as_str()).collect::<Vec<_>>();
        assert_eq!(
            names,
            vec![
                "01_schema.sql",
                "02_users.sql.gz",
                "03_dump.tar.gz",
                "04_backup.tgz",
                "orders-raw.csv",
                "orders.csv.gz"
            ]
        );
        assert_eq!(scanned[0].kind, "sql");
        assert!(!scanned[0].is_gzip);
        assert_eq!(scanned[1].kind, "sql");
        assert!(scanned[1].is_gzip);
        assert_eq!(scanned[2].kind, "sql");
        assert!(scanned[2].is_gzip);
        assert_eq!(scanned[3].kind, "sql");
        assert!(scanned[3].is_gzip);
        assert_eq!(scanned[4].kind, "csv");
        assert_eq!(scanned[4].inferred_table, "orders_raw");
        assert_eq!(scanned[5].inferred_table, "orders");
        assert!(scanned[5].is_gzip);

        let _ = std::fs::remove_dir_all(&dir);
    }

    fn write_test_tar_entry(out: &mut Vec<u8>, name: &str, typeflag: u8, data: &[u8]) {
        let write_header = |buf: &mut Vec<u8>, hname: &[u8], tf: u8, size: usize| {
            let mut hdr = [0u8; 512];
            let n = hname.len().min(100);
            hdr[..n].copy_from_slice(&hname[..n]);
            hdr[100..108].copy_from_slice(b"0000644\0");
            hdr[108..116].copy_from_slice(b"0000000\0");
            hdr[116..124].copy_from_slice(b"0000000\0");
            let size_oct = format!("{:011o}\0", size);
            hdr[124..136].copy_from_slice(size_oct.as_bytes());
            hdr[136..148].copy_from_slice(b"00000000000\0");
            hdr[156] = tf;
            hdr[148..156].fill(b' ');
            let sum: u32 = hdr.iter().map(|&b| b as u32).sum();
            let cksum = format!("{:06o}\0 ", sum);
            hdr[148..156].copy_from_slice(cksum.as_bytes());
            buf.extend_from_slice(&hdr);
        };

        let name_bytes = name.as_bytes();
        if name_bytes.len() > 100 {
            let mut long_payload = name_bytes.to_vec();
            long_payload.push(0);
            write_header(out, b"././@LongLink", b'L', long_payload.len());
            out.extend_from_slice(&long_payload);
            let pad = (512 - (long_payload.len() % 512)) % 512;
            out.extend(std::iter::repeat(0u8).take(pad));
        }
        write_header(out, name_bytes, typeflag, data.len());
        out.extend_from_slice(data);
        let pad = (512 - (data.len() % 512)) % 512;
        out.extend(std::iter::repeat(0u8).take(pad));
    }

    #[test]
    fn open_reader_streams_tar_gz_sql_entries_with_long_names_and_comments() {
        use flate2::write::GzEncoder;
        use flate2::Compression;
        use std::io::Write;

        let dir = std::env::temp_dir().join(format!(
            "boba_targz_test_{}",
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let archive_path = dir.join("mydb_dump.tar.gz");

        let mut tar_bytes = Vec::new();
        // Directory & non-SQL entries should be skipped cleanly.
        write_test_tar_entry(&mut tar_bytes, "mydb/", b'5', b"");
        write_test_tar_entry(&mut tar_bytes, "README.txt", b'0', b"ignore me");
        write_test_tar_entry(&mut tar_bytes, "._mydb_users.sql", b'0', b"mac metadata");
        // First SQL ends with a comment WITHOUT trailing newline.
        write_test_tar_entry(
            &mut tar_bytes,
            "mydb_users.sql",
            b'0',
            b"CREATE TABLE users (id INT);\n-- trailing comment",
        );
        // Second SQL has a >100-byte filename requiring GNU @LongLink.
        let long_name = format!("mydb_{}.sql", "orders_detail_archive_".repeat(5));
        assert!(long_name.len() > 100);
        write_test_tar_entry(
            &mut tar_bytes,
            &long_name,
            b'0',
            b"INSERT INTO users VALUES (1);\n",
        );
        tar_bytes.extend(std::iter::repeat(0u8).take(1024));

        let f = std::fs::File::create(&archive_path).unwrap();
        let mut gz = GzEncoder::new(f, Compression::fast());
        gz.write_all(&tar_bytes).unwrap();
        gz.finish().unwrap();

        let pos = Arc::new(AtomicU64::new(0));
        let (reader, is_gzip) =
            open_reader(archive_path.to_str().unwrap(), pos.clone()).unwrap();
        assert!(is_gzip);

        let mut stmts = Vec::new();
        split_stream(reader, 0, Dialect::MySql, |sql, _end| {
            stmts.push(sql);
            true
        })
        .unwrap();

        assert_eq!(stmts.len(), 2);
        assert!(stmts[0].contains("CREATE TABLE users"));
        assert!(stmts[1].contains("INSERT INTO users VALUES (1)"));
        assert!(pos.load(Ordering::Relaxed) > 0);

        // Archive containing no .sql files must fail loudly.
        let empty_archive = dir.join("empty_dump.tar.gz");
        let mut empty_tar = Vec::new();
        write_test_tar_entry(&mut empty_tar, "only.txt", b'0', b"not sql");
        empty_tar.extend(std::iter::repeat(0u8).take(1024));
        let ef = std::fs::File::create(&empty_archive).unwrap();
        let mut egz = GzEncoder::new(ef, Compression::fast());
        egz.write_all(&empty_tar).unwrap();
        egz.finish().unwrap();

        let (ereader, _) =
            open_reader(empty_archive.to_str().unwrap(), Arc::new(AtomicU64::new(0))).unwrap();
        let err = split_stream(ereader, 0, Dialect::MySql, |_, _| true).unwrap_err();
        assert!(err.contains("tidak berisi file .sql"), "got: {}", err);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unregister_import_if_matches_ignores_stale_epoch() {
        let id = format!("test_epoch_{}", uuid::Uuid::new_v4());
        let (ep1, sig1) = register_import(&id).unwrap();
        assert!(register_import(&id).is_err());

        unregister_import_if_matches(&id, ep1);
        let (ep2, sig2) = register_import(&id).unwrap();
        assert_ne!(ep1, ep2);

        // Stale unregister from ep1 must NOT remove ep2's entry!
        unregister_import_if_matches(&id, ep1);
        assert!(stop_import(&id, false));
        assert_eq!(sig1.load(Ordering::SeqCst), STOP_NONE);
        assert_eq!(sig2.load(Ordering::SeqCst), STOP_PAUSE);

        unregister_import_if_matches(&id, ep2);
        assert!(!stop_import(&id, true));
    }

    #[test]
    fn mysql_restore_old_var_null_detection_matches_only_safe_footer_statements() {
        let err = "error returned from database: 1231 (42000): Variable 'time_zone' can't be set to the value of 'NULL'";
        assert!(is_mysql_restore_old_var_null_msg(
            Dialect::MySql,
            "/*!40103 SET TIME_ZONE=@OLD_TIME_ZONE */",
            err
        ));
        assert!(is_mysql_restore_old_var_null_msg(
            Dialect::MySql,
            "/*!40101 SET SQL_MODE=@OLD_SQL_MODE */",
            "error returned from database: 1231 (42000): Variable 'sql_mode' can't be set to the value of 'NULL'"
        ));
        assert!(!is_mysql_restore_old_var_null_msg(
            Dialect::Postgres,
            "SET TIME_ZONE=@OLD_TIME_ZONE",
            err
        ));
        assert!(!is_mysql_restore_old_var_null_msg(
            Dialect::MySql,
            "SET TIME_ZONE='INVALID'",
            "error returned from database: 1298 (HY000): Unknown or incorrect time zone: 'INVALID'"
        ));
        assert!(!is_mysql_restore_old_var_null_msg(
            Dialect::MySql,
            "SET TIME_ZONE=NULL",
            err
        ));
    }

    #[test]
    fn resume_range_merging_and_duplicate_entry_detection_work_safely() {
        let mut ranges = vec![(200, 300), (50, 100), (100, 150), (120, 210)];
        merge_ranges(&mut ranges, 80);
        assert_eq!(ranges, vec![(50, 300)]);
        assert!(offset_in_ranges(150, &ranges));
        assert!(offset_in_ranges(300, &ranges));
        assert!(!offset_in_ranges(50, &ranges));
        assert!(!offset_in_ranges(301, &ranges));
        assert!(ranges_overlap(250, 350, &ranges));
        assert!(!ranges_overlap(300, 400, &ranges));

        assert!(is_mysql_duplicate_entry_msg(
            Dialect::MySql,
            "error returned from database: 1062 (23000): Duplicate entry '27060129' for key 'PRIMARY'"
        ));
        assert!(!is_mysql_duplicate_entry_msg(
            Dialect::Postgres,
            "duplicate entry 1062"
        ));
        assert!(!is_mysql_duplicate_entry_msg(
            Dialect::MySql,
            "error returned from database: 1146 (42S02): Table doesn't exist"
        ));
    }
}
