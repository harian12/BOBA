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

const READ_BUF_BYTES: usize = 1024 * 1024;
const MAX_STATEMENT_BYTES: usize = 256 * 1024 * 1024;
const CHANNEL_STATEMENTS: usize = 32;
const BATCH_MAX_STATEMENTS: usize = 500;
const BATCH_MAX_BYTES: usize = 1024 * 1024;
const BATCH_STATEMENT_MAX_BYTES: usize = 64 * 1024;
const COMMIT_EVERY_STATEMENTS: u64 = 50;
const COMMIT_EVERY_BYTES: usize = 8 * 1024 * 1024;
const STATEMENT_TIMEOUT: Duration = Duration::from_secs(15 * 60);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);
const STOP_POLL: Duration = Duration::from_millis(100);
const EMIT_INTERVAL: Duration = Duration::from_millis(250);
const MAX_RECONNECTS: u32 = 5;
const MAX_ERROR_LOG_LINES: u64 = 10_000;
const CSV_DEFAULT_BATCH_ROWS: usize = 2000;
const CSV_BATCH_MAX_BYTES: usize = 1024 * 1024;
const CSV_CHANNEL_BATCHES: usize = 8;
const CSV_MAX_FIELD_BYTES: usize = 32 * 1024 * 1024;
const CSV_PREVIEW_MAX_BYTES: usize = 64 * 1024;
const CSV_PREVIEW_SAMPLE_ROWS: usize = 5;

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

static ACTIVE_IMPORTS: OnceLock<Mutex<HashMap<String, Arc<AtomicU8>>>> = OnceLock::new();

fn active_imports() -> &'static Mutex<HashMap<String, Arc<AtomicU8>>> {
    ACTIVE_IMPORTS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Registers a job and returns its stop signal. Fails if the id is already running.
pub fn register_import(import_id: &str) -> Result<Arc<AtomicU8>, String> {
    let mut map = active_imports().lock();
    if map.contains_key(import_id) {
        return Err("Import dengan ID ini sedang berjalan".to_string());
    }
    let sig = Arc::new(AtomicU8::new(STOP_NONE));
    map.insert(import_id.to_string(), sig.clone());
    Ok(sig)
}

pub fn unregister_import(import_id: &str) {
    active_imports().lock().remove(import_id);
}

/// `cancel=false` pauses (keeps resume offset), `cancel=true` aborts.
pub fn stop_import(import_id: &str, cancel: bool) -> bool {
    if let Some(sig) = active_imports().lock().get(import_id) {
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
    cand: u8,
    star: bool,
    block_first: bool,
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
            cand: 0,
            star: false,
            block_first: false,
            tag: Vec::new(),
            closing: Vec::new(),
            body_start: 0,
            at_file_start,
        }
    }

    /// Feeds a byte. Returns true when the byte terminated a statement.
    fn feed(&mut self, b: u8) -> bool {
        self.buf.push(b);
        match self.st {
            St::Normal => self.normal(b),
            St::Single | St::Double => {
                if self.esc {
                    self.esc = false;
                } else if self.dialect == Dialect::MySql && b == b'\\' {
                    self.esc = true;
                } else if (self.st == St::Single && b == b'\'')
                    || (self.st == St::Double && b == b'"')
                {
                    self.st = St::Normal;
                }
                false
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
                    self.star = b == b'*';
                } else if self.star && b == b'/' {
                    self.st = St::Normal;
                    self.star = false;
                } else {
                    self.star = b == b'*';
                }
                false
            }
            St::DollarTag => {
                if b == b'$' {
                    self.closing.clear();
                    self.closing.push(b'$');
                    self.closing.extend_from_slice(&self.tag.clone());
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
                self.star = false;
                return false;
            }
            self.has_content = true;
        }
        match b {
            b';' => return true,
            b'\'' => {
                self.st = St::Single;
                self.has_content = true;
                self.esc = false;
            }
            b'"' => {
                self.st = St::Double;
                self.has_content = true;
                self.esc = false;
            }
            b'`' => {
                self.st = St::Backtick;
                self.has_content = true;
            }
            b'-' | b'/' => self.cand = b,
            b'#' if self.dialect == Dialect::MySql => self.st = St::LineComment,
            b'$' if self.dialect == Dialect::Postgres => {
                self.st = St::DollarTag;
                self.tag.clear();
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
        self.cand = 0;
        self.star = false;
        self.block_first = false;
        self.tag.clear();
        self.closing.clear();
        self.at_file_start = false;
        if !had {
            return None;
        }
        if bytes.last() == Some(&b';') {
            bytes.pop();
        }
        let s = String::from_utf8_lossy(&bytes);
        let t = s.trim().trim_start_matches('\u{feff}').trim();
        if t.is_empty() {
            None
        } else {
            Some(t.to_string())
        }
    }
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
        for (i, &b) in chunk.iter().enumerate() {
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

fn open_reader(
    path: &str,
    pos: Arc<AtomicU64>,
) -> Result<Box<dyn BufRead + Send>, String> {
    let mut f = std::fs::File::open(path).map_err(|e| format!("Gagal membuka file: {}", e))?;
    let mut magic = [0u8; 2];
    let n = f.read(&mut magic).unwrap_or(0);
    f.seek(SeekFrom::Start(0))
        .map_err(|e| format!("Gagal membaca file: {}", e))?;
    let counted = CountingRead { inner: f, pos };
    if n == 2 && magic == [0x1f, 0x8b] {
        let gz = flate2::read::MultiGzDecoder::new(BufReader::with_capacity(
            READ_BUF_BYTES,
            counted,
        ));
        Ok(Box::new(BufReader::with_capacity(READ_BUF_BYTES, gz)))
    } else {
        Ok(Box::new(BufReader::with_capacity(READ_BUF_BYTES, counted)))
    }
}

fn spawn_reader(
    path: String,
    start_offset: u64,
    dialect: Dialect,
    pos: Arc<AtomicU64>,
) -> Result<mpsc::Receiver<ReaderMsg>, String> {
    // open synchronously so "file not found" surfaces immediately
    let mut reader = open_reader(&path, pos)?;
    let (tx, rx) = mpsc::channel::<ReaderMsg>(CHANNEL_STATEMENTS);
    std::thread::spawn(move || {
        if start_offset > 0 {
            let mut skipped = 0u64;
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

fn is_batchable_insert(sql: &str) -> bool {
    sql.len() <= BATCH_STATEMENT_MAX_BYTES && matches!(first_keyword(sql).as_str(), "INSERT" | "REPLACE")
}

fn is_tx_control(kw: &str) -> bool {
    matches!(kw, "BEGIN" | "START" | "COMMIT" | "ROLLBACK" | "END")
}

fn is_ddl(kw: &str) -> bool {
    matches!(
        kw,
        "CREATE" | "DROP" | "ALTER" | "TRUNCATE" | "RENAME" | "LOCK" | "UNLOCK" | "VACUUM"
    )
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
    committed_off: u64,
    committed_snap: Snapshot,
    error_log_lines: u64,
    error_log_path: String,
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
                self.tx = Tx { open: true, stmts: 0, bytes: 0, last_end: self.committed_off };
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
                self.tx.stmts = 0;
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
        }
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
        let autocommit_mode = ddl || (self.skip_errors && self.dialect == Dialect::Postgres);
        if autocommit_mode {
            self.commit().await?;
        } else {
            self.begin().await?;
        }
        match self.run(&st.sql).await? {
            Ok(n) => {
                self.prog.rows.fetch_add(n, Ordering::Relaxed);
                self.prog.stmts.fetch_add(1, Ordering::Relaxed);
            }
            Err(e) => {
                let idx = self.prog.stmts.load(Ordering::Relaxed)
                    + self.prog.failed.load(Ordering::Relaxed)
                    + 1;
                if self.skip_errors {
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
        self.tx.last_end = st.end_offset;
        if autocommit_mode {
            self.committed_off = st.end_offset;
            self.committed_snap = self.prog.snapshot();
        } else {
            self.tx.stmts += 1;
            self.tx.bytes += st.sql.len();
            if self.tx.stmts >= COMMIT_EVERY_STATEMENTS || self.tx.bytes >= COMMIT_EVERY_BYTES {
                self.commit().await?;
            }
        }
        Ok(())
    }

    async fn exec_batch(&mut self, batch: &[Stmt]) -> Result<(), Outcome> {
        // flush pending single statements so a failing batch can be rolled back alone
        self.commit().await?;
        let mut joined = String::with_capacity(batch.iter().map(|s| s.sql.len() + 2).sum());
        for s in batch {
            joined.push_str(&s.sql);
            joined.push_str(";\n");
        }
        self.begin().await?;
        match self.run(&joined).await? {
            Ok(n) => {
                self.prog.rows.fetch_add(n, Ordering::Relaxed);
                self.prog.stmts.fetch_add(batch.len() as u64, Ordering::Relaxed);
                self.tx.last_end = batch.last().map(|s| s.end_offset).unwrap_or(self.committed_off);
                self.commit().await
            }
            Err(_) => {
                // find the offending statement: redo one by one
                self.rollback_quiet().await;
                for s in batch {
                    self.exec_single(s).await?;
                }
                Ok(())
            }
        }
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
    let conn = match connect(&cfg, &req.selected_db).await {
        Ok(c) => c,
        Err(e) => return Outcome::ConnError { msg: e, offset: resume },
    };

    let is_csv = req.mode.as_deref() == Some("csv");
    let skip_errors = req.on_error.as_deref() == Some("skip");

    prog.file_pos.store(0, Ordering::Relaxed);
    let mut sql_rx = None;
    let mut csv_rx = None;
    if is_csv {
        match spawn_csv_reader(req, resume, dialect, skip_errors, prog.file_pos.clone()) {
            Ok(r) => csv_rx = Some(r),
            Err(e) => return Outcome::Fatal { msg: e, offset: resume },
        }
    } else {
        match spawn_reader(req.file_path.clone(), resume, dialect, prog.file_pos.clone()) {
            Ok(r) => sql_rx = Some(r),
            Err(e) => return Outcome::Fatal { msg: e, offset: resume },
        }
    }

    let mut ex = Exec {
        conn,
        dialect,
        stop,
        prog,
        skip_errors,
        tx: Tx { open: false, stmts: 0, bytes: 0, last_end: resume },
        committed_off: resume,
        committed_snap: prog.snapshot(),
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

    let drive_res = if let Some(mut rx) = csv_rx {
        drive_csv(&mut ex, &mut rx).await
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
                if is_batchable_insert(&first.sql) {
                    let mut bytes = first.sql.len();
                    batch.push(first);
                    while batch.len() < BATCH_MAX_STATEMENTS && bytes < BATCH_MAX_BYTES {
                        match rx.try_recv() {
                            Ok(ReaderMsg::Stmt(s)) if is_batchable_insert(&s.sql) => {
                                bytes += s.sql.len();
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
        cb,
        error_log: if req.on_error.as_deref() == Some("skip") { error_log } else { String::new() },
        last_emit: Mutex::new(Instant::now() - EMIT_INTERVAL),
        rate: Mutex::new(RateState { at: Instant::now(), rows: 0, ema: 0.0 }),
    };

    let mut resume = req.start_offset.unwrap_or(0);
    let mut attempt: u32 = 0;
    let mut last_snap = prog.snapshot();
    prog.emit_tick(resume, 0, true);

    loop {
        let outcome = attempt_once(&resolver, &req, &stop, &prog, None, resume, attempt > 0).await;
        let is_csv = req.mode.as_deref() == Some("csv");
        let unit_label = if is_csv { "baris" } else { "statement" };
        match outcome {
            Outcome::Completed => {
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
                if cancel {
                    prog.emit_final("cancelled", "Import dibatalkan".to_string(), offset, true);
                } else {
                    prog.emit_final("paused", "Import dijeda".to_string(), offset, true);
                }
                return;
            }
            Outcome::SqlError { msg, offset } => {
                prog.emit_final("error", msg, offset, true);
                return;
            }
            Outcome::Fatal { msg, offset } => {
                prog.emit_final("error", msg, offset, false);
                return;
            }
            Outcome::ConnError { msg, offset } => {
                attempt += 1;
                prog.attempt.store(attempt, Ordering::Relaxed);
                if attempt > MAX_RECONNECTS {
                    prog.emit_final(
                        "error",
                        format!("Koneksi terputus dan gagal tersambung ulang: {}", msg),
                        offset,
                        true,
                    );
                    return;
                }
                prog.restore(last_snap);
                resume = offset;
                prog.emit_final(
                    "reconnecting",
                    format!("Koneksi bermasalah ({}). Menyambung ulang ({}/{})...", msg, attempt, MAX_RECONNECTS),
                    offset,
                    true,
                );
                let wait = Duration::from_secs((2u64 << attempt.min(4)).min(30));
                let mut waited = Duration::ZERO;
                while waited < wait {
                    if stop.load(Ordering::SeqCst) != STOP_NONE {
                        break;
                    }
                    tokio::time::sleep(STOP_POLL).await;
                    waited += STOP_POLL;
                }
                // counters at the last commit of the failed attempt were restored; keep as the new base
                last_snap = prog.snapshot();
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
    let mut in_quotes = false;
    let mut quoted_field = false;
    let mut pending_quote_end = false;
    let mut pending_cr = false;
    let mut saw_any_byte = false;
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
                saw_any_byte = true;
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
                        field_bytes.extend_from_slice(&bom_buf);
                        bom_buf.clear();
                        saw_any_byte = true;
                    }
                }
            }

            if pending_cr {
                pending_cr = false;
                if b == b'\n' {
                    reader.consume(consumed);
                    push_field(&mut fields, &mut field_bytes, quoted_field);
                    if fields.len() == 1 && !fields[0].quoted && fields[0].value.is_empty() {
                        fields.clear();
                        quoted_field = false;
                        pending_quote_end = false;
                        saw_any_byte = false;
                        return read_csv_record(reader, delim, offset, strip_bom, record_num);
                    }
                    return Ok(Some(CsvRecord {
                        fields,
                        end_offset: *offset,
                    }));
                } else {
                    // CR alone terminated the previous record; rewind this byte
                    consumed -= 1;
                    *offset -= 1;
                    reader.consume(consumed);
                    push_field(&mut fields, &mut field_bytes, quoted_field);
                    if fields.len() == 1 && !fields[0].quoted && fields[0].value.is_empty() {
                        fields.clear();
                        quoted_field = false;
                        pending_quote_end = false;
                        saw_any_byte = false;
                        return read_csv_record(reader, delim, offset, strip_bom, record_num);
                    }
                    return Ok(Some(CsvRecord {
                        fields,
                        end_offset: *offset,
                    }));
                }
            }

            if in_quotes {
                saw_any_byte = true;
                if b == b'"' {
                    in_quotes = false;
                    pending_quote_end = true;
                } else {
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
                continue;
            }

            if pending_quote_end {
                pending_quote_end = false;
                if b == b'"' {
                    // Escaped double quote inside quoted field
                    field_bytes.push(b'"');
                    in_quotes = true;
                    continue;
                }
                // Otherwise fall through to normal delimiter/newline handling
            }

            if b == b'"' && !quoted_field && field_bytes.iter().all(|c| c.is_ascii_whitespace()) {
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
                continue;
            }

            if b == b'\n' {
                reader.consume(consumed);
                push_field(&mut fields, &mut field_bytes, quoted_field);
                if fields.len() == 1 && !fields[0].quoted && fields[0].value.is_empty() {
                    fields.clear();
                    quoted_field = false;
                    pending_quote_end = false;
                    saw_any_byte = false;
                    return read_csv_record(reader, delim, offset, strip_bom, record_num);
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
    match dialect {
        Dialect::MySql => {
            for ch in field.value.chars() {
                match ch {
                    '\0' => out.push_str("\\0"),
                    '\n' => out.push_str("\\n"),
                    '\r' => out.push_str("\\r"),
                    '\\' => out.push_str("\\\\"),
                    '\'' => out.push_str("\\'"),
                    '\x1a' => out.push_str("\\Z"),
                    c => out.push(c),
                }
            }
        }
        Dialect::Postgres => {
            for ch in field.value.chars() {
                if ch == '\0' {
                    continue;
                }
                if ch == '\'' {
                    out.push_str("''");
                } else {
                    out.push(ch);
                }
            }
        }
        Dialect::Sqlite => {
            for ch in field.value.chars() {
                if ch == '\'' {
                    out.push_str("''");
                } else {
                    out.push(ch);
                }
            }
        }
    }
    out.push('\'');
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

struct CsvBatch {
    sql: String,
    row_count: u64,
    end_offset: u64,
    /// Populated only when `skip_errors` is true so a failing batch can retry row-by-row.
    single_rows: Vec<(u64, String)>,
}

enum CsvReaderMsg {
    Batch(CsvBatch),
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
    pos: Arc<AtomicU64>,
) -> Result<mpsc::Receiver<CsvReaderMsg>, String> {
    let target_table = req
        .target_table
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Tabel tujuan CSV belum dipilih".to_string())?
        .to_string();
    let delim = parse_delimiter_byte(req.csv_delimiter.as_deref())?;
    let has_header = req.csv_has_header.unwrap_or(true);
    let batch_rows = req
        .csv_batch_rows
        .unwrap_or(CSV_DEFAULT_BATCH_ROWS)
        .clamp(100, 10_000);
    let empty_as_null = req.csv_empty_as_null.unwrap_or(true);
    let path = req.file_path.clone();

    // Open synchronously so file errors surface immediately.
    let (mut reader, is_gzip) = open_csv_file_at(&path, pos.clone())?;
    let (tx, rx) = mpsc::channel::<CsvReaderMsg>(CSV_CHANNEL_BATCHES);

    std::thread::spawn(move || {
        let mut offset = 0u64;
        let mut strip_bom = true;
        let q_tbl = quote_ident(dialect, &target_table);

        // Read header (or peek column count if no header) from offset 0.
        let header_cols: Vec<String> = if has_header {
            match read_csv_record(&mut reader, delim, &mut offset, &mut strip_bom, 1) {
                Ok(Some(rec)) => {
                    let cols: Vec<String> = rec.fields.into_iter().map(|f| f.value).collect();
                    if cols.is_empty() || cols.iter().any(|c| c.trim().is_empty()) {
                        let _ = tx.blocking_send(CsvReaderMsg::Err(
                            "CSV tidak valid: header kolom tidak boleh kosong".to_string(),
                        ));
                        return;
                    }
                    cols
                }
                Ok(None) => {
                    let _ = tx.blocking_send(CsvReaderMsg::Err(
                        "CSV tidak berisi header atau data".to_string(),
                    ));
                    return;
                }
                Err(e) => {
                    let _ = tx.blocking_send(CsvReaderMsg::Err(e));
                    return;
                }
            }
        } else {
            Vec::new()
        };

        let expected_cols = header_cols.len();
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

        let mut sql_buf = String::with_capacity(CSV_BATCH_MAX_BYTES + 4096);
        let mut single_rows: Vec<(u64, String)> = Vec::new();
        let mut rows_in_batch = 0u64;
        let mut last_end = offset;
        let mut row_num = if has_header { 1u64 } else { 0u64 };

        let flush = |sql_buf: &mut String,
                     single_rows: &mut Vec<(u64, String)>,
                     rows_in_batch: &mut u64,
                     last_end: u64|
         -> bool {
            if *rows_in_batch == 0 {
                return true;
            }
            let sql = std::mem::replace(
                sql_buf,
                String::with_capacity(CSV_BATCH_MAX_BYTES + 4096),
            );
            let sr = std::mem::take(single_rows);
            let rc = *rows_in_batch;
            *rows_in_batch = 0;
            tx.blocking_send(CsvReaderMsg::Batch(CsvBatch {
                sql,
                row_count: rc,
                end_offset: last_end,
                single_rows: sr,
            }))
            .is_ok()
        };

        loop {
            let rec = match read_csv_record(&mut reader, delim, &mut offset, &mut strip_bom, row_num + 1) {
                Ok(Some(r)) => r,
                Ok(None) => break,
                Err(e) => {
                    let _ = flush(&mut sql_buf, &mut single_rows, &mut rows_in_batch, last_end);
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
                    if tx
                        .blocking_send(CsvReaderMsg::SkippedRow {
                            row_num,
                            err: msg,
                            snippet,
                        })
                        .is_err()
                    {
                        return;
                    }
                    last_end = rec.end_offset;
                    continue;
                } else {
                    let _ = flush(&mut sql_buf, &mut single_rows, &mut rows_in_batch, last_end);
                    let _ = tx.blocking_send(CsvReaderMsg::Err(msg));
                    return;
                }
            }

            if rows_in_batch == 0 {
                sql_buf.push_str(&insert_prefix);
            } else {
                sql_buf.push_str(", ");
            }
            let tup_start = sql_buf.len();
            format_csv_row_tuple(dialect, &rec.fields, empty_as_null, &mut sql_buf);
            if skip_errors {
                let mut one = String::with_capacity(insert_prefix.len() + (sql_buf.len() - tup_start));
                one.push_str(&insert_prefix);
                one.push_str(&sql_buf[tup_start..]);
                single_rows.push((row_num, one));
            }
            rows_in_batch += 1;
            last_end = rec.end_offset;

            if rows_in_batch as usize >= batch_rows || sql_buf.len() >= CSV_BATCH_MAX_BYTES {
                if !flush(&mut sql_buf, &mut single_rows, &mut rows_in_batch, last_end) {
                    return;
                }
            }
        }

        if flush(&mut sql_buf, &mut single_rows, &mut rows_in_batch, last_end) {
            let _ = tx.blocking_send(CsvReaderMsg::Eof);
        }
    });

    Ok(rx)
}

async fn drive_csv(ex: &mut Exec<'_>, rx: &mut mpsc::Receiver<CsvReaderMsg>) -> Result<(), Outcome> {
    loop {
        let sig = ex.stop.load(Ordering::SeqCst);
        if sig != STOP_NONE {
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
            CsvReaderMsg::Eof => return Ok(()),
            CsvReaderMsg::Err(e) => {
                return Err(Outcome::Fatal {
                    msg: e,
                    offset: ex.committed_off,
                })
            }
            CsvReaderMsg::SkippedRow { row_num, err, snippet } => {
                ex.prog.failed.fetch_add(1, Ordering::Relaxed);
                ex.log_skipped(row_num, &snippet, &err);
            }
            CsvReaderMsg::Batch(batch) => {
                ex.begin().await?;
                match ex.run(&batch.sql).await? {
                    Ok(n) => {
                        let affected = if n > 0 { n } else { batch.row_count };
                        ex.prog.rows.fetch_add(affected, Ordering::Relaxed);
                        ex.prog.stmts.fetch_add(1, Ordering::Relaxed);
                        ex.tx.last_end = batch.end_offset;
                        ex.commit().await?;
                    }
                    Err(e) => {
                        ex.rollback_quiet().await;
                        if ex.skip_errors && !batch.single_rows.is_empty() {
                            ex.begin().await?;
                            for (row_num, single_sql) in &batch.single_rows {
                                match ex.run(single_sql).await? {
                                    Ok(n) => {
                                        let affected = if n > 0 { n } else { 1 };
                                        ex.prog.rows.fetch_add(affected, Ordering::Relaxed);
                                        ex.prog.stmts.fetch_add(1, Ordering::Relaxed);
                                    }
                                    Err(row_err) => {
                                        ex.prog.failed.fetch_add(1, Ordering::Relaxed);
                                        ex.log_skipped(*row_num, single_sql, &row_err.to_string());
                                    }
                                }
                            }
                            ex.tx.last_end = batch.end_offset;
                            ex.commit().await?;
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
}
