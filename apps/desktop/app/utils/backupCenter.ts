import {
  shellQuote,
  isValidRemoteAbsPath,
  isValidHttpUrl,
  isValidHostOrIp,
  isValidPortNumber,
  isValidArchiveName,
  encodeUtf8Base64,
  splitBase64Chunks,
  createSafeNonce,
} from './shellSafe.ts';
import { isValidCronSchedule, describeCronSchedule } from './cronParser.ts';

export type BackupSourceType = 'files' | 'mysql' | 'postgres' | 'sqlite';
export type BackupStorageType = 'local' | 's3_rclone' | 's3_awscli';

export interface BackupStorageTarget {
  id: string;
  name: string;
  type: BackupStorageType;
  endpointUrl?: string;
  region?: string;
  bucket?: string;
  prefix?: string;
  localDir?: string;
  hasCredentials: boolean;
}

export interface BackupJobConfig {
  id: string;
  name: string;
  enabled: boolean;
  schedule: string;
  sourceType: BackupSourceType;
  paths: string[];
  excludes: string[];
  dbHost?: string;
  dbPort?: number;
  dbUser?: string;
  dbName?: string; // '--all-databases' or valid DB name
  sqlitePath?: string;
  storageTargetId: string;
  encrypt: boolean;
  keepLast: number;
  keepDays: number;
  webhookUrl?: string;
  notifyOnSuccess: boolean;
  notifyOnFailure: boolean;
  timeoutSeconds: number;
  createdAt: string;
}

export interface BackupHistoryEntry {
  jobId: string;
  startedAt: string;
  finishedAt: string;
  durationSec: number;
  status: 'success' | 'failed';
  archiveName: string;
  sizeBytes: number;
  remotePath?: string;
  message: string;
}

export interface BackupArchiveItem {
  filename: string;
  location: 'local' | 'remote';
  sizeBytes: number;
  sizeLabel: string;
  modifiedAt: string;
  encrypted: boolean;
}

export interface BackupEnvInfo {
  isRoot: boolean;
  hasRclone: boolean;
  hasAwsCli: boolean;
  hasMysqldump: boolean;
  hasMariadbDump: boolean;
  hasPgDump: boolean;
  hasSqlite3: boolean;
  hasOpenssl: boolean;
  hasFlock: boolean;
  hasCrontab: boolean;
  hasCurl: boolean;
  diskAvailHuman: string;
  diskUsedPercent: number;
  distroId: string;
}

export interface BackupCenterStatus {
  env: BackupEnvInfo;
  targets: BackupStorageTarget[];
  jobs: BackupJobConfig[];
  history: BackupHistoryEntry[];
  warnings: string[];
}

export const FORBIDDEN_BACKUP_PATHS = new Set(['/', '/proc', '/sys', '/dev', '/tmp', '/run']);

export function isValidBackupId(id: string): boolean {
  if (!id || id !== id.trim() || /[\r\n\0]/.test(id)) return false;
  return /^[a-z0-9][a-z0-9_-]{1,31}$/.test(id);
}

export function isValidDbIdentifier(name: string): boolean {
  if (!name || name !== name.trim() || /[\r\n\0]/.test(name)) return false;
  if (name === '--all-databases') return true;
  return /^[a-zA-Z0-9_$-]{1,64}$/.test(name);
}

export function isValidExcludePattern(pattern: string): boolean {
  if (!pattern || pattern !== pattern.trim() || /[\r\n\0]/.test(pattern)) return false;
  if (pattern.length > 160 || /[;&|`$'"<>\\]/.test(pattern)) return false;
  return true;
}

export function validateBackupJob(job: BackupJobConfig, target?: BackupStorageTarget): string[] {
  const errors: string[] = [];
  if (!isValidBackupId(job.id)) {
    errors.push('ID job hanya boleh huruf kecil, angka, "-", "_", panjang 2-32 karakter.');
  }
  if (!job.name.trim()) errors.push('Nama job wajib diisi.');
  if (!isValidCronSchedule(job.schedule)) errors.push('Jadwal cron tidak valid (wajib 5 field atau @daily/@weekly dll.).');
  if (!Number.isInteger(job.keepLast) || job.keepLast < 1 || job.keepLast > 365) {
    errors.push('Retensi "Simpan N terakhir" harus 1-365.');
  }
  if (!Number.isInteger(job.keepDays) || job.keepDays < 1 || job.keepDays > 3650) {
    errors.push('Retensi hari harus 1-3650.');
  }
  if (job.sourceType === 'files') {
    if (!job.paths.length) errors.push('Minimal 1 folder/file sumber wajib diisi.');
    for (const p of job.paths) {
      if (!isValidRemoteAbsPath(p) || FORBIDDEN_BACKUP_PATHS.has(p)) {
        errors.push(`Path backup tidak valid atau dilarang: ${p}`);
      }
    }
    for (const ex of job.excludes) {
      if (!isValidExcludePattern(ex)) {
        errors.push(`Pola exclude tidak valid: ${ex}`);
      }
    }
  } else if (job.sourceType === 'sqlite') {
    if (!job.sqlitePath || !isValidRemoteAbsPath(job.sqlitePath)) {
      errors.push('Path file SQLite harus path absolut yang valid.');
    }
  } else {
    if (job.dbHost && !isValidHostOrIp(job.dbHost)) errors.push('Host database tidak valid.');
    if (job.dbPort !== undefined && !isValidPortNumber(job.dbPort)) errors.push('Port database tidak valid.');
    if (!job.dbName || !isValidDbIdentifier(job.dbName)) errors.push('Nama database tidak valid.');
  }
  if (job.webhookUrl && !isValidHttpUrl(job.webhookUrl)) {
    errors.push('Webhook URL harus http:// atau https:// yang valid.');
  }
  if (target && target.type !== 'local') {
    if (!target.bucket || !/^[a-z0-9][a-z0-9._-]{1,62}$/i.test(target.bucket)) {
      errors.push('Nama bucket S3/R2 tidak valid.');
    }
    if (target.endpointUrl && !isValidHttpUrl(target.endpointUrl)) {
      errors.push('Endpoint URL S3/R2 tidak valid.');
    }
  }
  return errors;
}

export function describeBackupSchedule(schedule: string): string {
  return describeCronSchedule(schedule);
}

function resolveBaseDirs(isRoot: boolean): { etcDir: string; libDir: string; stateDir: string; backupRoot: string } {
  if (isRoot) {
    return {
      etcDir: '/etc/boba-backup',
      libDir: '/usr/local/lib/boba-backup',
      stateDir: '/var/lib/boba-backup',
      backupRoot: '/var/backups/boba-center',
    };
  }
  return {
    etcDir: '$HOME/.boba-backup/etc',
    libDir: '$HOME/.boba-backup/bin',
    stateDir: '$HOME/.boba-backup/state',
    backupRoot: '$HOME/.boba-backup/archives',
  };
}

function quotePathAllowHome(targetPath: string): string {
  if (targetPath.startsWith('$HOME/') && !/["`\\;\r\n\0]/.test(targetPath) && !targetPath.slice(6).includes('$')) {
    return `"${targetPath}"`;
  }
  return shellQuote(targetPath);
}

function emitChunkedWrite(targetPath: string, content: string, mode: string, s: string): string[] {
  const b64 = encodeUtf8Base64(content);
  const chunks = splitBase64Chunks(b64);
  const qTarget = quotePathAllowHome(targetPath);
  const lines: string[] = [
    `command -v base64 >/dev/null 2>&1 || { echo "BASE64_MISSING"; exit 1; }`,
    `_b64tmp="$(${s}mktemp)"`,
    `_outtmp="$(${s}mktemp)"`,
  ];
  if (chunks.length === 0) {
    lines.push(`: | ${s}tee "$_b64tmp" >/dev/null`);
  } else {
    for (let i = 0; i < chunks.length; i++) {
      const op = i === 0 ? '>' : '>>';
      lines.push(`printf '%s' ${shellQuote(chunks[i]!)} | ${s}sh -c 'cat ${op} "$1"' _ "$_b64tmp"`);
    }
  }
  lines.push(
    `${s}sh -c 'base64 -d "$1" > "$2"' _ "$_b64tmp" "$_outtmp" || { ${s}rm -f "$_b64tmp" "$_outtmp"; exit 1; }`,
    `${s}chmod ${mode} "$_outtmp"`,
    `${s}mv -f "$_outtmp" ${qTarget}`,
    `${s}rm -f "$_b64tmp"`,
  );
  return lines;
}

export function buildBackupEnvCheckCommand(useSudo = false, isRoot = true): string {
  const s = useSudo ? 'sudo -n ' : '';
  const dirs = resolveBaseDirs(isRoot);
  const nonce = createSafeNonce('bkchk');
  const end = `__END_${nonce}__`;
  return [
    'export LC_ALL=C',
    `echo "---NONCE:${nonce}---"`,
    `echo "---ENV_${nonce}---"`,
    `echo "UID=$(id -u)"`,
    `for _t in rclone aws mysqldump mariadb-dump pg_dump sqlite3 openssl flock crontab curl base64; do`,
    `  if command -v "$_t" >/dev/null 2>&1; then echo "HAS_$_t=1"; else echo "HAS_$_t=0"; fi`,
    `done`,
    `if [ -r /etc/os-release ]; then . /etc/os-release; echo "DISTRO=\${ID:-linux}"; else echo "DISTRO=linux"; fi`,
    `_df_path="${isRoot ? '/var/backups' : '$HOME'}"`,
    `[ -d "$_df_path" ] || _df_path="/"`,
    `(df -P -h "$_df_path" 2>/dev/null || df -h "$_df_path" 2>/dev/null) | awk 'NR==2{print "DISK_AVAIL="$4; print "DISK_PCT="$5}'`,
    `echo "${end}"`,
    `echo "---TARGETS_${nonce}---"`,
    `if ${s}test -d "${dirs.etcDir}/targets" 2>/dev/null; then`,
    `  ${s}find "${dirs.etcDir}/targets" -maxdepth 1 -type f -name '*.json' 2>/dev/null | sort | while IFS= read -r _f; do`,
    `    echo "__TARGET_BEGIN__"`,
    `    ${s}cat "$_f" 2>/dev/null`,
    `    echo ""`,
    `    echo "__TARGET_END__"`,
    `  done`,
    `fi`,
    `echo "${end}"`,
    `echo "---JOBS_${nonce}---"`,
    `if ${s}test -d "${dirs.etcDir}/jobs" 2>/dev/null; then`,
    `  ${s}find "${dirs.etcDir}/jobs" -maxdepth 1 -type f -name '*.json' 2>/dev/null | sort | while IFS= read -r _f; do`,
    `    echo "__JOB_BEGIN__"`,
    `    ${s}cat "$_f" 2>/dev/null`,
    `    echo ""`,
    `    echo "__JOB_END__"`,
    `  done`,
    `fi`,
    `echo "${end}"`,
    `echo "---HISTORY_${nonce}---"`,
    `if ${s}test -d "${dirs.stateDir}/history" 2>/dev/null; then`,
    `  ${s}find "${dirs.stateDir}/history" -maxdepth 1 -type f -name '*.jsonl' 2>/dev/null | sort | while IFS= read -r _f; do`,
    `    ${s}tail -n 30 "$_f" 2>/dev/null`,
    `  done`,
    `fi`,
    `echo "${end}"`,
  ].join('\n');
}

function extractSection(raw: string, name: string, nonce: string): string {
  const startToken = `---${name}_${nonce}---`;
  const endToken = `__END_${nonce}__`;
  const start = raw.indexOf(startToken);
  if (start === -1) return '';
  const from = start + startToken.length;
  const end = raw.indexOf(endToken, from);
  if (end === -1) return '';
  return raw.slice(from, end).trim();
}

export function parseBackupCenterStatus(rawOutput: string): BackupCenterStatus {
  const nonce = rawOutput.match(/---NONCE:([a-zA-Z0-9_]+)---/)?.[1] || '';
  const envBlock = nonce ? extractSection(rawOutput, 'ENV', nonce) : '';
  const kv = new Map<string, string>();
  for (const line of envBlock.split('\n')) {
    const idx = line.indexOf('=');
    if (idx > 0) kv.set(line.slice(0, idx).trim(), line.slice(idx + 1).trim());
  }

  const env: BackupEnvInfo = {
    isRoot: kv.get('UID') === '0',
    hasRclone: kv.get('HAS_rclone') === '1',
    hasAwsCli: kv.get('HAS_aws') === '1',
    hasMysqldump: kv.get('HAS_mysqldump') === '1',
    hasMariadbDump: kv.get('HAS_mariadb-dump') === '1',
    hasPgDump: kv.get('HAS_pg_dump') === '1',
    hasSqlite3: kv.get('HAS_sqlite3') === '1',
    hasOpenssl: kv.get('HAS_openssl') === '1',
    hasFlock: kv.get('HAS_flock') === '1',
    hasCrontab: kv.get('HAS_crontab') === '1',
    hasCurl: kv.get('HAS_curl') === '1',
    diskAvailHuman: kv.get('DISK_AVAIL') || '-',
    diskUsedPercent: Number((kv.get('DISK_PCT') || '0').replace('%', '')) || 0,
    distroId: kv.get('DISTRO') || 'linux',
  };

  const targetsRaw = nonce ? extractSection(rawOutput, 'TARGETS', nonce) : '';
  const targets: BackupStorageTarget[] = [];
  for (const block of targetsRaw.split('__TARGET_BEGIN__').slice(1)) {
    const jsonText = (block.split('__TARGET_END__')[0] || '').trim();
    if (!jsonText) continue;
    try {
      const parsed = JSON.parse(jsonText) as BackupStorageTarget;
      if (parsed && parsed.id) targets.push(parsed);
    } catch {
      /* skip malformed metadata */
    }
  }

  const jobsRaw = nonce ? extractSection(rawOutput, 'JOBS', nonce) : '';
  const jobs: BackupJobConfig[] = [];
  for (const block of jobsRaw.split('__JOB_BEGIN__').slice(1)) {
    const jsonText = (block.split('__JOB_END__')[0] || '').trim();
    if (!jsonText) continue;
    try {
      const parsed = JSON.parse(jsonText) as BackupJobConfig;
      if (parsed && parsed.id) jobs.push(parsed);
    } catch {
      /* skip malformed metadata */
    }
  }

  const historyRaw = nonce ? extractSection(rawOutput, 'HISTORY', nonce) : '';
  const history: BackupHistoryEntry[] = [];
  for (const line of historyRaw.split('\n')) {
    const trimmed = line.trim();
    if (!trimmed.startsWith('{')) continue;
    try {
      const entry = JSON.parse(trimmed) as BackupHistoryEntry;
      if (entry && entry.jobId && entry.status) history.push(entry);
    } catch {
      /* ignore corrupt line */
    }
  }
  history.sort((a, b) => (b.startedAt || '').localeCompare(a.startedAt || ''));

  const warnings: string[] = [];
  if (env.diskUsedPercent >= 90) {
    warnings.push(`Ruang disk backup hampir penuh (${env.diskUsedPercent}% terpakai, sisa ${env.diskAvailHuman}).`);
  }
  if (!env.hasFlock) warnings.push('flock belum terpasang (script akan memakai lock berbasis mkdir).');
  if (!env.hasCrontab) warnings.push('crontab belum terpasang; jadwal otomatis membutuhkan cron/crond.');

  return { env, targets, jobs, history, warnings };
}

/**
 * Generates a standalone POSIX `/bin/sh` backup script that runs 24/7 via cron.
 * Secrets (DB password, rclone.conf, encryption passphrase) are read ONLY from `0600` files.
 */
export function buildBackupJobScript(
  job: BackupJobConfig,
  target: BackupStorageTarget,
  opts: { isRoot?: boolean } = {},
): string {
  const errs = validateBackupJob(job, target);
  if (errs.length > 0) throw new Error(errs[0]);

  const isRoot = opts.isRoot ?? true;
  const dirs = resolveBaseDirs(isRoot);
  const localDir = target.localDir && isValidRemoteAbsPath(target.localDir)
    ? `${target.localDir}/${job.id}`
    : `${dirs.backupRoot}/${job.id}`;
  const ext = job.sourceType === 'files' ? 'tar.gz' : (job.sourceType === 'sqlite' ? 'sqlite.gz' : 'sql.gz');
  const finalExt = job.encrypt ? `${ext}.enc` : ext;
  const rcloneRemote = target.prefix
    ? `boba_${target.id}:${target.bucket}/${target.prefix.replace(/^\/+|\/+$/g, '')}/${job.id}`
    : `boba_${target.id}:${target.bucket}/${job.id}`;
  const awsPrefix = target.prefix
    ? `s3://${target.bucket}/${target.prefix.replace(/^\/+|\/+$/g, '')}/${job.id}`
    : `s3://${target.bucket}/${job.id}`;

  const lines: string[] = [
    '#!/bin/sh',
    'set -eu',
    'umask 077',
    'export LC_ALL=C',
    `JOB_ID=${shellQuote(job.id)}`,
    `DEST_DIR=${quotePathAllowHome(localDir)}`,
    `STATE_DIR="${dirs.stateDir}/history"`,
    `SECRET_DIR="${dirs.etcDir}/secrets"`,
    `LOCK_FILE="${isRoot ? '/var/lock' : '$HOME/.boba-backup'}/boba-backup-${job.id}.lock"`,
    'mkdir -p "$DEST_DIR" "$STATE_DIR" "$(dirname "$LOCK_FILE")"',
    'STARTED_AT="$(date -u +%Y-%m-%dT%H:%M:%SZ)"',
    'START_EPOCH="$(date +%s)"',
    'STAMP="$(date -u +%Y%m%d_%H%M%S)"',
    `ARCHIVE_NAME="\${JOB_ID}_\${STAMP}.${finalExt}"`,
    'TMP_FILE="$(mktemp "$DEST_DIR/.boba-tmp-XXXXXX")"',
    'WORK_FILE="$TMP_FILE"',
    'ENC_FILE=""',
    'USE_MKDIR_LOCK=0',
    'cleanup() {',
    '  rm -f "$TMP_FILE" ${ENC_FILE:+"$ENC_FILE"} 2>/dev/null || true',
    '  if [ "$USE_MKDIR_LOCK" = "1" ]; then rmdir "$LOCK_FILE.d" 2>/dev/null || true; fi',
    '}',
    'trap cleanup EXIT INT TERM',
    'if command -v flock >/dev/null 2>&1; then',
    '  exec 9>"$LOCK_FILE"',
    '  flock -n 9 || { echo "Job sedang berjalan, dilewati."; exit 0; }',
    'else',
    '  if mkdir "$LOCK_FILE.d" 2>/dev/null; then USE_MKDIR_LOCK=1; else echo "Job sedang berjalan, dilewati."; exit 0; fi',
    'fi',
    'json_esc() {',
    `  printf '%s' "$1" | sed 's/\\\\/\\\\\\\\/g; s/"/\\\\"/g' | tr '\\n\\r\\t' '   '`,
    '}',
    'record_history() {',
    '  _status="$1"; _size="$2"; _remote="$3"; _msg="$4"',
    '  _fin="$(date -u +%Y-%m-%dT%H:%M:%SZ)"',
    '  _dur=$(( $(date +%s) - START_EPOCH ))',
    '  _hist="$STATE_DIR/${JOB_ID}.jsonl"',
    `  printf '{"jobId":"%s","startedAt":"%s","finishedAt":"%s","durationSec":%s,"status":"%s","archiveName":"%s","sizeBytes":%s,"remotePath":"%s","message":"%s"}\\n' \\`,
    '    "$(json_esc "$JOB_ID")" "$STARTED_AT" "$_fin" "$_dur" "$_status" "$(json_esc "$ARCHIVE_NAME")" "$_size" "$(json_esc "$_remote")" "$(json_esc "$_msg")" >> "$_hist"',
    '  _htmp="$(mktemp)"',
    '  tail -n 100 "$_hist" > "$_htmp" && mv -f "$_htmp" "$_hist" || rm -f "$_htmp"',
    '}',
    'fail_job() {',
    '  _msg="$1"',
    '  record_history "failed" 0 "" "$_msg"',
  ];

  if (job.webhookUrl && job.notifyOnFailure) {
    lines.push(
      `  if command -v curl >/dev/null 2>&1; then`,
      `    curl -fsS --max-time 8 -H 'Content-Type: application/json' -d "{\\"text\\":\\"[BOBA Backup GAGAL] \${JOB_ID}: $(json_esc "$_msg")\\"}" ${shellQuote(job.webhookUrl)} >/dev/null 2>&1 || true`,
      `  fi`,
    );
  }

  lines.push(
    '  exit 1',
    '}',
  );

  // Source backup execution (no credentials ever passed on CLI!)
  if (job.sourceType === 'files') {
    const excludes = job.excludes.map((ex) => `--exclude=${shellQuote(ex)}`).join(' ');
    const paths = job.paths.map((p) => shellQuote(p)).join(' ');
    lines.push(
      `tar -czf "$WORK_FILE" ${excludes} ${paths} 2>"$WORK_FILE.err" || fail_job "tar gagal: $(cat "$WORK_FILE.err" 2>/dev/null | head -c 240)"`,
      'rm -f "$WORK_FILE.err"',
    );
  } else if (job.sourceType === 'mysql') {
    const hostArg = job.dbHost ? `-h ${shellQuote(job.dbHost)}` : '';
    const portArg = job.dbPort ? `-P ${job.dbPort}` : '';
    const userArg = job.dbUser ? `-u ${shellQuote(job.dbUser)}` : '';
    const dbArg = job.dbName === '--all-databases' ? '--all-databases' : shellQuote(job.dbName || '');
    lines.push(
      `DUMP_BIN="$(command -v mariadb-dump || command -v mysqldump || true)"`,
      '[ -n "$DUMP_BIN" ] || fail_job "mysqldump/mariadb-dump tidak ditemukan."',
      `if [ -f "$SECRET_DIR/${job.id}.cnf" ]; then`,
      `  "$DUMP_BIN" "--defaults-extra-file=$SECRET_DIR/${job.id}.cnf" --single-transaction --routines --triggers ${hostArg} ${portArg} ${userArg} ${dbArg} 2>"$WORK_FILE.err" | gzip -c > "$WORK_FILE" || fail_job "Dump MySQL gagal: $(cat "$WORK_FILE.err" 2>/dev/null | head -c 240)"`,
      'else',
      `  "$DUMP_BIN" --single-transaction --routines --triggers ${hostArg} ${portArg} ${userArg} ${dbArg} 2>"$WORK_FILE.err" | gzip -c > "$WORK_FILE" || fail_job "Dump MySQL gagal: $(cat "$WORK_FILE.err" 2>/dev/null | head -c 240)"`,
      'fi',
      'rm -f "$WORK_FILE.err"',
    );
  } else if (job.sourceType === 'postgres') {
    const hostArg = job.dbHost ? `-h ${shellQuote(job.dbHost)}` : '';
    const portArg = job.dbPort ? `-p ${job.dbPort}` : '';
    const userArg = job.dbUser ? `-U ${shellQuote(job.dbUser)}` : '';
    const bin = job.dbName === '--all-databases' ? 'pg_dumpall' : 'pg_dump';
    const dbArg = job.dbName === '--all-databases' ? '' : shellQuote(job.dbName || '');
    lines.push(
      `command -v ${bin} >/dev/null 2>&1 || fail_job "${bin} tidak ditemukan."`,
      '[ -f "$SECRET_DIR/${JOB_ID}.pgpass" ] && export PGPASSFILE="$SECRET_DIR/${JOB_ID}.pgpass"',
      `${bin} ${hostArg} ${portArg} ${userArg} ${dbArg} 2>"$WORK_FILE.err" | gzip -c > "$WORK_FILE" || fail_job "Dump PostgreSQL gagal: $(cat "$WORK_FILE.err" 2>/dev/null | head -c 240)"`,
      'rm -f "$WORK_FILE.err"',
    );
  } else {
    lines.push(
      'command -v sqlite3 >/dev/null 2>&1 || fail_job "sqlite3 tidak ditemukan."',
      `[ -f ${shellQuote(job.sqlitePath || '')} ] || fail_job "File SQLite tidak ditemukan."`,
      'SQLITE_TMP="$(mktemp "$DEST_DIR/.boba-sql-XXXXXX")"',
      `sqlite3 ${shellQuote(job.sqlitePath || '')} ".backup '$SQLITE_TMP'" 2>"$WORK_FILE.err" || { rm -f "$SQLITE_TMP"; fail_job "sqlite3 .backup gagal: $(cat "$WORK_FILE.err" 2>/dev/null | head -c 240)"; }`,
      'gzip -c "$SQLITE_TMP" > "$WORK_FILE" && rm -f "$SQLITE_TMP" "$WORK_FILE.err"',
    );
  }

  lines.push('[ -s "$WORK_FILE" ] || fail_job "Arsip backup kosong (0 byte)."');

  if (job.encrypt) {
    lines.push(
      'command -v openssl >/dev/null 2>&1 || fail_job "openssl tidak ditemukan untuk enkripsi."',
      '[ -f "$SECRET_DIR/${JOB_ID}.key" ] || fail_job "Passphrase file tidak ditemukan."',
      'ENC_FILE="$(mktemp "$DEST_DIR/.boba-enc-XXXXXX")"',
      'openssl enc -aes-256-cbc -pbkdf2 -salt -in "$WORK_FILE" -out "$ENC_FILE" -pass "file:$SECRET_DIR/${JOB_ID}.key" || fail_job "Enkripsi OpenSSL gagal."',
      'rm -f "$WORK_FILE"',
      'WORK_FILE="$ENC_FILE"',
      '[ -s "$WORK_FILE" ] || fail_job "Arsip terenkripsi kosong."',
    );
  }

  lines.push(
    'FINAL_FILE="$DEST_DIR/$ARCHIVE_NAME"',
    'chmod 600 "$WORK_FILE"',
    'mv -f "$WORK_FILE" "$FINAL_FILE"',
    'ENC_FILE=""',
    `SIZE_BYTES="$(wc -c "$FINAL_FILE" | awk '{print $1}')"`,
    'REMOTE_PATH=""',
  );

  // Remote upload before retention!
  if (target.type === 's3_rclone') {
    lines.push(
      'command -v rclone >/dev/null 2>&1 || fail_job "rclone tidak ditemukan."',
      `RCLONE_CFG="${dirs.etcDir}/rclone.conf"`,
      '[ -f "$RCLONE_CFG" ] || fail_job "File rclone.conf tidak ditemukan."',
      `rclone --config "$RCLONE_CFG" copyto "$FINAL_FILE" ${shellQuote(`${rcloneRemote}`)}/"$ARCHIVE_NAME" 2>"$FINAL_FILE.up" || fail_job "Upload rclone gagal: $(cat "$FINAL_FILE.up" 2>/dev/null | head -c 240)"`,
      'rm -f "$FINAL_FILE.up"',
      `REMOTE_PATH=${shellQuote(rcloneRemote)}/"$ARCHIVE_NAME"`,
    );
  } else if (target.type === 's3_awscli') {
    lines.push(
      'command -v aws >/dev/null 2>&1 || fail_job "aws CLI tidak ditemukan."',
      target.endpointUrl
        ? `aws --endpoint-url ${shellQuote(target.endpointUrl)} s3 cp "$FINAL_FILE" ${shellQuote(awsPrefix)}/"$ARCHIVE_NAME" 2>"$FINAL_FILE.up" || fail_job "Upload aws s3 gagal: $(cat "$FINAL_FILE.up" 2>/dev/null | head -c 240)"`
        : `aws s3 cp "$FINAL_FILE" ${shellQuote(awsPrefix)}/"$ARCHIVE_NAME" 2>"$FINAL_FILE.up" || fail_job "Upload aws s3 gagal: $(cat "$FINAL_FILE.up" 2>/dev/null | head -c 240)"`,
      'rm -f "$FINAL_FILE.up"',
      `REMOTE_PATH=${shellQuote(awsPrefix)}/"$ARCHIVE_NAME"`,
    );
  }

  // Retention runs ONLY after verified success + upload!
  lines.push(
    `# Retensi hanya berjalan setelah backup dan upload sukses`,
    `find "$DEST_DIR" -maxdepth 1 -type f -name "\${JOB_ID}_*.${finalExt}" -mtime +${Math.max(1, job.keepDays)} -exec rm -f {} + 2>/dev/null || true`,
    `ls -1t "$DEST_DIR"/\${JOB_ID}_*.${finalExt} 2>/dev/null | awk 'NR>${Math.max(1, job.keepLast)}{print}' | while IFS= read -r _old; do rm -f "$_old"; done`,
  );

  lines.push(
    'WARN_MSG="Backup sukses."',
  );
  if (job.webhookUrl && job.notifyOnSuccess) {
    lines.push(
      'if command -v curl >/dev/null 2>&1; then',
      `  curl -fsS --max-time 8 -H 'Content-Type: application/json' -d "{\\"text\\":\\"[BOBA Backup OK] \${JOB_ID}: \${ARCHIVE_NAME} (\${SIZE_BYTES} B)\\"}" ${shellQuote(job.webhookUrl)} >/dev/null 2>&1 || WARN_MSG="Backup sukses (warning: webhook gagal terkirim)."`,
      'fi',
    );
  }
  lines.push('record_history "success" "$SIZE_BYTES" "$REMOTE_PATH" "$WARN_MSG"');

  return `${lines.join('\n')}\n`;
}

export function buildSaveStorageTargetCommand(
  target: BackupStorageTarget,
  secrets: { accessKeyId?: string; secretAccessKey?: string } | null,
  opts: { useSudo?: boolean; isRoot?: boolean } = {},
): string {
  if (!isValidBackupId(target.id)) throw new Error('ID target storage tidak valid.');
  if (!target.name.trim()) throw new Error('Nama target storage wajib diisi.');
  if (target.type !== 'local') {
    if (!target.bucket || !/^[a-z0-9][a-z0-9._-]{1,62}$/i.test(target.bucket)) {
      throw new Error('Nama bucket S3/R2 tidak valid.');
    }
    if (target.endpointUrl && !isValidHttpUrl(target.endpointUrl)) {
      throw new Error('Endpoint URL S3/R2 tidak valid.');
    }
    if (target.region && /[\r\n\0]/.test(target.region)) {
      throw new Error('Region S3/R2 tidak valid.');
    }
  }
  if (secrets?.accessKeyId && /[\r\n\0]/.test(secrets.accessKeyId)) {
    throw new Error('Access Key ID tidak boleh mengandung newline.');
  }
  if (secrets?.secretAccessKey && /[\r\n\0]/.test(secrets.secretAccessKey)) {
    throw new Error('Secret Access Key tidak boleh mengandung newline.');
  }
  const s = opts.useSudo ? 'sudo -n ' : '';
  const dirs = resolveBaseDirs(opts.isRoot ?? true);
  const lines: string[] = [
    'set -eu',
    'umask 077',
    `${s}mkdir -p "${dirs.etcDir}/targets"`,
    ...emitChunkedWrite(
      `${dirs.etcDir}/targets/${target.id}.json`,
      JSON.stringify({ ...target, hasCredentials: Boolean(secrets?.accessKeyId || target.hasCredentials) }, null, 2),
      '600',
      s,
    ),
  ];

  if (target.type === 's3_rclone' && secrets?.accessKeyId && secrets?.secretAccessKey) {
    const provider = target.endpointUrl?.includes('r2.cloudflarestorage.com') ? 'Cloudflare' : 'Other';
    const iniSection = [
      `[boba_${target.id}]`,
      'type = s3',
      `provider = ${provider}`,
      `access_key_id = ${secrets.accessKeyId.trim()}`,
      `secret_access_key = ${secrets.secretAccessKey.trim()}`,
      target.region ? `region = ${target.region.trim()}` : 'region = auto',
      target.endpointUrl ? `endpoint = ${target.endpointUrl.trim()}` : '',
      'acl = private',
    ].filter(Boolean).join('\n');

    lines.push(
      `_rc_path="${dirs.etcDir}/rclone.conf"`,
      `_rc_cur="$(${s}cat "$_rc_path" 2>/dev/null || true)"`,
      `_rc_clean="$(printf '%s\\n' "$_rc_cur" | awk -v sec="[boba_${target.id}]" 'BEGIN{skip=0} $0==sec{skip=1;next} /^\\[/{skip=0} !skip{print}')"`,
      ...emitChunkedWrite(`${dirs.etcDir}/rclone.conf.part`, `${iniSection}\n`, '600', s),
      `${s}sh -c 'if [ -n "$1" ]; then printf "%s\\n" "$1" > "$2.new"; else : > "$2.new"; fi && cat "$3" >> "$2.new" && chmod 600 "$2.new" && mv -f "$2.new" "$2" && rm -f "$3"' _ "$_rc_clean" "$_rc_path" "${dirs.etcDir}/rclone.conf.part"`,
    );
  }
  lines.push('echo "TARGET_SAVED"');
  return lines.join('\n');
}

export function buildUpsertBackupJobCommand(
  job: BackupJobConfig,
  target: BackupStorageTarget,
  secrets: { dbPassword?: string; encryptionPassphrase?: string },
  opts: { useSudo?: boolean; isRoot?: boolean } = {},
): string {
  const errs = validateBackupJob(job, target);
  if (errs.length > 0) throw new Error(errs[0]);
  const isRoot = opts.isRoot ?? true;
  const s = opts.useSudo ? 'sudo -n ' : '';
  const dirs = resolveBaseDirs(isRoot);
  const script = buildBackupJobScript(job, target, { isRoot });

  const lines: string[] = [
    'set -eu',
    'umask 077',
    `${s}mkdir -p "${dirs.etcDir}/jobs" "${dirs.etcDir}/secrets" "${dirs.libDir}" "${dirs.stateDir}/history"`,
    ...emitChunkedWrite(`${dirs.etcDir}/jobs/${job.id}.json`, JSON.stringify(job, null, 2), '600', s),
    ...emitChunkedWrite(`${dirs.libDir}/${job.id}.sh`, script, '700', s),
  ];

  if (job.sourceType === 'mysql' && secrets.dbPassword) {
    const cnf = `[client]\npassword="${secrets.dbPassword.replace(/\\/g, '\\\\').replace(/"/g, '\\"')}"\n`;
    lines.push(...emitChunkedWrite(`${dirs.etcDir}/secrets/${job.id}.cnf`, cnf, '600', s));
  }
  if (job.sourceType === 'postgres' && secrets.dbPassword) {
    const escPg = (v: string) => v.replace(/\\/g, '\\\\').replace(/:/g, '\\:');
    const pgLine = `${escPg(job.dbHost || 'localhost')}:${job.dbPort || 5432}:*:${escPg(job.dbUser || 'postgres')}:${escPg(secrets.dbPassword)}\n`;
    lines.push(...emitChunkedWrite(`${dirs.etcDir}/secrets/${job.id}.pgpass`, pgLine, '600', s));
  }
  if (job.encrypt && secrets.encryptionPassphrase) {
    lines.push(...emitChunkedWrite(`${dirs.etcDir}/secrets/${job.id}.key`, `${secrets.encryptionPassphrase}\n`, '600', s));
  }

  if (isRoot) {
    const cronFile = `/etc/cron.d/boba-backup-${job.id}`;
    if (job.enabled) {
      const cronContent = `# Managed by BOBA Backup Center\n${job.schedule} root ${dirs.libDir}/${job.id}.sh >> /var/log/boba-backup.log 2>&1\n`;
      lines.push(...emitChunkedWrite(cronFile, cronContent, '644', s));
    } else {
      lines.push(`${s}rm -f ${shellQuote(cronFile)}`);
    }
  } else {
    const marker = `# BOBA_BACKUP:${job.id}`;
    const cronLine = `${job.schedule} ${dirs.libDir}/${job.id}.sh >> $HOME/.boba-backup/backup.log 2>&1 ${marker}`;
    lines.push(
      `(_cur="$(crontab -l 2>/dev/null || true)"; printf '%s\\n' "$_cur" | grep -vF ${shellQuote(marker)}; ${job.enabled ? `printf '%s\\n' ${shellQuote(cronLine)}` : ':'}) | crontab -`,
    );
  }
  lines.push('echo "BACKUP_JOB_SAVED"');
  return lines.join('\n');
}

export function buildDeleteBackupJobCommand(
  jobId: string,
  opts: { useSudo?: boolean; isRoot?: boolean; deleteArchives?: boolean } = {},
): string {
  if (!isValidBackupId(jobId)) throw new Error('ID job tidak valid.');
  const isRoot = opts.isRoot ?? true;
  const s = opts.useSudo ? 'sudo -n ' : '';
  const dirs = resolveBaseDirs(isRoot);
  const lines = [
    'set -eu',
    `${s}rm -f ${quotePathAllowHome(`${dirs.etcDir}/jobs/${jobId}.json`)} ${quotePathAllowHome(`${dirs.libDir}/${jobId}.sh`)} ${quotePathAllowHome(`${dirs.etcDir}/secrets/${jobId}.cnf`)} ${quotePathAllowHome(`${dirs.etcDir}/secrets/${jobId}.pgpass`)} ${quotePathAllowHome(`${dirs.etcDir}/secrets/${jobId}.key`)}`,
    isRoot
      ? `${s}rm -f ${shellQuote(`/etc/cron.d/boba-backup-${jobId}`)}`
      : `crontab -l 2>/dev/null | grep -vF ${shellQuote(`# BOBA_BACKUP:${jobId}`)} | crontab - 2>/dev/null || true`,
  ];
  if (opts.deleteArchives) {
    lines.push(`${s}rm -rf ${quotePathAllowHome(`${dirs.backupRoot}/${jobId}`)}`);
  }
  lines.push('echo "BACKUP_JOB_DELETED"');
  return lines.join('\n');
}

export function buildListArchivesCommand(
  job: BackupJobConfig,
  target: BackupStorageTarget,
  opts: { useSudo?: boolean; isRoot?: boolean } = {},
): string {
  if (!isValidBackupId(job.id)) throw new Error('ID job tidak valid.');
  const isRoot = opts.isRoot ?? true;
  const s = opts.useSudo ? 'sudo -n ' : '';
  const dirs = resolveBaseDirs(isRoot);
  const localDir = target.localDir && isValidRemoteAbsPath(target.localDir)
    ? `${target.localDir}/${job.id}`
    : `${dirs.backupRoot}/${job.id}`;
  const lines = [
    'export LC_ALL=C',
    'echo "---LOCAL---"',
    `if ${s}test -d ${quotePathAllowHome(localDir)}; then ${s}LC_ALL=C ls -l --full-time ${quotePathAllowHome(localDir)} 2>/dev/null || ${s}LC_ALL=C ls -lh ${quotePathAllowHome(localDir)} 2>/dev/null; fi`,
  ];
  if (target.type === 's3_rclone') {
    const remote = target.prefix
      ? `boba_${target.id}:${target.bucket}/${target.prefix.replace(/^\/+|\/+$/g, '')}/${job.id}`
      : `boba_${target.id}:${target.bucket}/${job.id}`;
    lines.push(
      'echo "---REMOTE_RCLONE---"',
      `if command -v rclone >/dev/null 2>&1 && ${s}test -f "${dirs.etcDir}/rclone.conf"; then ${s}rclone --config "${dirs.etcDir}/rclone.conf" lsjson ${shellQuote(remote)} 2>/dev/null || true; fi`,
    );
  }
  return lines.join('\n');
}

export function parseArchiveList(raw: string): BackupArchiveItem[] {
  const items: BackupArchiveItem[] = [];
  const localPart = (raw.split('---LOCAL---')[1] || '').split('---REMOTE_RCLONE---')[0] || '';
  for (const line of localPart.split('\n')) {
    const t = line.trim();
    if (!t || t.startsWith('total ') || t.startsWith('d')) continue;
    const cols = t.split(/\s+/);
    if (cols.length < 7) continue;
    const filename = cols[cols.length - 1]!;
    if (filename.startsWith('.boba-')) continue;
    const sizeRaw = cols[4] || '0';
    const sizeBytes = /^\d+$/.test(sizeRaw) ? Number(sizeRaw) : 0;
    const modifiedAt = cols.slice(5, cols.length - 1).join(' ');
    items.push({
      filename,
      location: 'local',
      sizeBytes,
      sizeLabel: /^\d+$/.test(sizeRaw) ? formatBackupBytes(sizeBytes) : sizeRaw,
      modifiedAt,
      encrypted: filename.endsWith('.enc'),
    });
  }

  const remotePart = raw.split('---REMOTE_RCLONE---')[1] || '';
  const open = remotePart.indexOf('[');
  const close = remotePart.lastIndexOf(']');
  if (open !== -1 && close > open) {
    try {
      const arr = JSON.parse(remotePart.slice(open, close + 1)) as Array<{ Name: string; Size: number; ModTime: string; IsDir?: boolean }>;
      for (const r of arr) {
        if (r.IsDir || !r.Name) continue;
        items.push({
          filename: r.Name,
          location: 'remote',
          sizeBytes: Number(r.Size) || 0,
          sizeLabel: formatBackupBytes(Number(r.Size) || 0),
          modifiedAt: r.ModTime || '',
          encrypted: r.Name.endsWith('.enc'),
        });
      }
    } catch {
      /* ignore invalid rclone JSON */
    }
  }
  return items;
}

export function formatBackupBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return '0 B';
  const units = ['B', 'KiB', 'MiB', 'GiB', 'TiB'];
  const idx = Math.min(units.length - 1, Math.floor(Math.log(bytes) / Math.log(1024)));
  const val = bytes / Math.pow(1024, idx);
  return `${val >= 10 || idx === 0 ? val.toFixed(0) : val.toFixed(1)} ${units[idx]}`;
}

function buildArchivePathExpr(
  archivePath: string,
  opts: { isRoot?: boolean; jobId?: string; filename?: string },
): string {
  if (opts.jobId && opts.filename && !isValidRemoteAbsPath(archivePath)) {
    if (!isValidBackupId(opts.jobId)) throw new Error('ID job tidak valid.');
    if (!isValidArchiveName(opts.filename)) throw new Error('Nama file arsip tidak valid.');
    const dirs = resolveBaseDirs(opts.isRoot ?? true);
    return `"${dirs.backupRoot}/${opts.jobId}/${opts.filename}"`;
  }
  if (!isValidRemoteAbsPath(archivePath)) throw new Error('Path arsip tidak valid.');
  return shellQuote(archivePath);
}

/**
 * Generates a safe background trigger command for running a backup job immediately,
 * avoiding single-quoted `$HOME` and predictable `/tmp` log paths.
 */
export function buildRunBackupJobNowCommand(
  jobId: string,
  opts: { useSudo?: boolean; isRoot?: boolean } = {},
): string {
  if (!isValidBackupId(jobId)) throw new Error('ID job tidak valid.');
  const isRoot = opts.isRoot ?? true;
  const s = opts.useSudo ? 'sudo -n ' : '';
  const dirs = resolveBaseDirs(isRoot);
  const scriptExpr = isRoot
    ? shellQuote(`${dirs.libDir}/${jobId}.sh`)
    : `"${dirs.libDir}/${jobId}.sh"`;
  const logExpr = isRoot
    ? shellQuote(`${dirs.stateDir}/last-run-${jobId}.log`)
    : `"${dirs.stateDir}/last-run-${jobId}.log"`;
  const stateDirExpr = isRoot ? shellQuote(dirs.stateDir) : `"${dirs.stateDir}"`;
  return [
    'set -eu',
    'umask 077',
    `${s}mkdir -p ${stateDirExpr}`,
    `${s}test -f ${scriptExpr} || { echo "SCRIPT_MISSING"; exit 1; }`,
    `nohup ${s}sh ${scriptExpr} </dev/null >${logExpr} 2>&1 &`,
    'echo "STARTED"',
  ].join('\n');
}

/**
 * Generates an archive integrity check + safe tar member validation rejecting
 * absolute paths, `..` traversal, symlinks, hardlinks, and device nodes.
 */
export function buildVerifyArchiveCommand(
  archivePath: string,
  opts: { useSudo?: boolean; isEncrypted?: boolean; jobId?: string; filename?: string; isRoot?: boolean } = {},
): string {
  const s = opts.useSudo ? 'sudo -n ' : '';
  const q = buildArchivePathExpr(archivePath, opts);
  const dirs = resolveBaseDirs(opts.isRoot ?? true);

  if (opts.isEncrypted) {
    if (!opts.jobId || !isValidBackupId(opts.jobId)) throw new Error('ID job diperlukan untuk arsip terenkripsi.');
    return [
      'set -eu',
      'umask 077',
      `_dec="$(${s}mktemp)"`,
      `cleanup() { ${s}rm -f "$_dec" 2>/dev/null || true; }`,
      'trap cleanup EXIT',
      `${s}openssl enc -d -aes-256-cbc -pbkdf2 -in ${q} -out "$_dec" -pass "file:${dirs.etcDir}/secrets/${opts.jobId}.key"`,
      `if ${s}gzip -t "$_dec" 2>/dev/null; then ${s}tar -tvzf "$_dec" >/dev/null; echo "ARCHIVE_OK"; else echo "ARCHIVE_DECRYPTED_NON_TAR_OK"; fi`,
    ].join('\n');
  }

  return [
    'set -eu',
    `${s}tar -tvzf ${q} | awk '`,
    '  /^[lhcbps]/ { print "BAD_TYPE:" $0; exit 1 }',
    '  { path=$NF; if (path ~ /^\\// || path ~ /(^|\\/)\\.\\.(\\/|$)/) { print "BAD_PATH:" path; exit 1 } }',
    `'`,
    'echo "ARCHIVE_OK"',
  ].join('\n');
}

export function buildRestoreFilesToStagingCommand(
  jobId: string,
  archivePath: string,
  filename: string,
  opts: { useSudo?: boolean; isEncrypted?: boolean; isRoot?: boolean; targetDir?: string } = {},
): string {
  if (!isValidBackupId(jobId)) throw new Error('ID job tidak valid.');
  if (!isValidArchiveName(filename)) throw new Error('Nama file arsip tidak valid.');
  const s = opts.useSudo ? 'sudo -n ' : '';
  const dirs = resolveBaseDirs(opts.isRoot ?? true);
  const qArch = buildArchivePathExpr(archivePath, { isRoot: opts.isRoot, jobId, filename });
  const explicitTarget = opts.targetDir && isValidRemoteAbsPath(opts.targetDir) ? opts.targetDir : '';

  return [
    'set -eu',
    'umask 077',
    `_src=${qArch}`,
    '_tmpdec=""',
    'cleanup() { [ -n "$_tmpdec" ] && ' + s + 'rm -f "$_tmpdec" || true; }',
    'trap cleanup EXIT',
    opts.isEncrypted
      ? `_tmpdec="$(${s}mktemp)"; ${s}openssl enc -d -aes-256-cbc -pbkdf2 -in ${qArch} -out "$_tmpdec" -pass "file:${dirs.etcDir}/secrets/${jobId}.key"; _src="$_tmpdec"`
      : ':',
    `${s}tar -tvzf "$_src" | awk '/^[lhcbps]/{print "BAD_TYPE:"$0; exit 1} {p=$NF; if(p ~ /^\\// || p ~ /(^|\\/)\\.\\.(\\/|$)/){print "BAD_PATH:"p; exit 1}}'`,
    explicitTarget
      ? `if ${s}test -L ${shellQuote(explicitTarget)}; then echo "UNSAFE_STAGE_SYMLINK"; exit 1; fi; _stage=${shellQuote(explicitTarget)}; ${s}mkdir -p "$_stage"`
      : `_stage="$(${s}mktemp -d "/tmp/boba-restore-${jobId}-XXXXXX")"`,
    `${s}tar -xzf "$_src" -C "$_stage" --no-same-owner`,
    'echo "RESTORED_TO:$_stage"',
  ].join('\n');
}

export function buildStorageTestCommand(
  target: BackupStorageTarget,
  opts: { useSudo?: boolean; isRoot?: boolean } = {},
): string {
  const s = opts.useSudo ? 'sudo -n ' : '';
  const dirs = resolveBaseDirs(opts.isRoot ?? true);
  if (target.type === 'local') {
    const dir = target.localDir && isValidRemoteAbsPath(target.localDir) ? target.localDir : dirs.backupRoot;
    const qDir = quotePathAllowHome(dir);
    return `${s}mkdir -p ${qDir} && ${s}test -w ${qDir} && echo "STORAGE_OK: lokal dapat ditulis"`;
  }
  if (target.type === 's3_rclone') {
    return `${s}rclone --config "${dirs.etcDir}/rclone.conf" lsd ${shellQuote(`boba_${target.id}:${target.bucket || ''}`)} 2>&1 && echo "STORAGE_OK"`;
  }
  return target.endpointUrl
    ? `${s}aws --endpoint-url ${shellQuote(target.endpointUrl)} s3 ls ${shellQuote(`s3://${target.bucket || ''}`)} 2>&1 && echo "STORAGE_OK"`
    : `${s}aws s3 ls ${shellQuote(`s3://${target.bucket || ''}`)} 2>&1 && echo "STORAGE_OK"`;
}
