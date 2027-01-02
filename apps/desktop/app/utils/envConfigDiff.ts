import {
  shellQuote,
  isValidRemoteAbsPath,
  encodeUtf8Base64,
  splitBase64Chunks,
  createSafeNonce,
} from './shellSafe.ts';

export type EnvStage = 'development' | 'staging' | 'production' | 'other';

export interface EnvSnapshotItem {
  id: string;
  session_id: string;
  label: string;
  remote_path: string;
  environment: EnvStage;
  content: string;
  key_count: number;
  sha256: string;
  created_at: string;
  restart_hint?: string;
}

export interface EnvEntry {
  key: string;
  value: string;
  rawLine: string;
  lineNumber: number;
  quoted: '"' | "'" | 'none';
  hasExportPrefix: boolean;
}

export type EnvDiffKind = 'added' | 'removed' | 'changed' | 'unchanged';

export interface EnvDiffRow {
  key: string;
  kind: EnvDiffKind;
  leftValue?: string;
  rightValue?: string;
  leftLine?: number;
  rightLine?: number;
  isSensitive: boolean;
}

export interface EnvLintIssue {
  severity: 'error' | 'warn' | 'info';
  code:
    | 'DUPLICATE_KEY'
    | 'SPACE_AROUND_EQ'
    | 'UNQUOTED_SPACE'
    | 'EMPTY_VALUE'
    | 'MISSING_FROM_EXAMPLE'
    | 'PROD_DEBUG_ENABLED'
    | 'WEBROOT_EXPOSURE'
    | 'INVALID_LINE';
  lineNumber?: number;
  key?: string;
  message: string;
}

export const MAX_ENV_FILE_BYTES = 128 * 1024; // 128 KB Vault limit

const SAFE_NON_SENSITIVE_KEYS = new Set([
  'APP_ENV',
  'APP_NAME',
  'APP_URL',
  'APP_DEBUG',
  'APP_LOCALE',
  'APP_FALLBACK_LOCALE',
  'NODE_ENV',
  'PORT',
  'HOST',
  'LOG_LEVEL',
  'LOG_CHANNEL',
  'TZ',
  'TIMEZONE',
  'DEBUG',
  'CACHE_DRIVER',
  'QUEUE_CONNECTION',
  'SESSION_DRIVER',
]);

export function isSensitiveEnvKey(key: string): boolean {
  const upper = key.trim().toUpperCase();
  if (!upper) return true;
  if (SAFE_NON_SENSITIVE_KEYS.has(upper)) return false;
  return true;
}

export function maskEnvValue(value: string): string {
  if (!value) return '(kosong)';
  return '••••••••';
}

export function normalizeLineEndings(content: string): string {
  return String(content ?? '').replace(/\r\n/g, '\n').replace(/\r/g, '\n');
}

export function isWebrootExposedEnvPath(remotePath: string): boolean {
  const p = remotePath.trim().toLowerCase();
  return /\/(?:public|public_html|htdocs|wwwroot)\/(?:.*\/)?\.env/.test(p);
}

/**
 * Parses a `.env` file supporting `export` prefix, single/double quotes,
 * multiline quoted values (e.g. PEM keys), escaped quotes, and inline `#` comments outside quotes.
 */
export function parseEnvFile(content: string): { entries: EnvEntry[]; invalidLines: Array<{ lineNumber: number; text: string }> } {
  const text = normalizeLineEndings(content);
  const lines = text.split('\n');
  const entries: EnvEntry[] = [];
  const invalidLines: Array<{ lineNumber: number; text: string }> = [];

  let i = 0;
  while (i < lines.length) {
    const lineNum = i + 1;
    const raw = lines[i]!;
    const trimmed = raw.trim();
    i += 1;

    if (!trimmed || trimmed.startsWith('#')) continue;

    let body = trimmed;
    let hasExportPrefix = false;
    if (/^export\s+/.test(body)) {
      hasExportPrefix = true;
      body = body.replace(/^export\s+/, '');
    }

    const eqIdx = body.indexOf('=');
    if (eqIdx === -1) {
      invalidLines.push({ lineNumber: lineNum, text: raw });
      continue;
    }

    const keyRaw = body.slice(0, eqIdx);
    const key = keyRaw.trim();
    if (!/^[A-Za-z_][A-Za-z0-9_.-]*$/.test(key)) {
      invalidLines.push({ lineNumber: lineNum, text: raw });
      continue;
    }

    let valPart = body.slice(eqIdx + 1);
    const valTrimStart = valPart.replace(/^\s+/, '');
    const firstChar = valTrimStart[0];

    if (firstChar === '"' || firstChar === "'") {
      const quote = firstChar;
      let acc = '';
      let rawAccum = raw;
      let pos = 1;
      let cur = valTrimStart;
      let closed = false;

      while (!closed) {
        while (pos < cur.length) {
          const ch = cur[pos]!;
          if (quote === '"' && ch === '\\' && pos + 1 < cur.length) {
            const nxt = cur[pos + 1]!;
            if (nxt === 'n') acc += '\n';
            else if (nxt === 'r') acc += '\r';
            else if (nxt === 't') acc += '\t';
            else acc += nxt;
            pos += 2;
            continue;
          }
          if (ch === quote) {
            closed = true;
            pos += 1;
            break;
          }
          acc += ch;
          pos += 1;
        }
        if (!closed && i < lines.length) {
          acc += '\n';
          const nextLine = lines[i]!;
          rawAccum += `\n${nextLine}`;
          cur = nextLine;
          pos = 0;
          i += 1;
        } else {
          break;
        }
      }

      entries.push({
        key,
        value: acc,
        rawLine: rawAccum,
        lineNumber: lineNum,
        quoted: quote,
        hasExportPrefix,
      });
    } else {
      // Unquoted value: strip inline comment preceded by whitespace
      const hashIdx = valPart.search(/\s+#/);
      if (hashIdx !== -1) {
        valPart = valPart.slice(0, hashIdx);
      }
      entries.push({
        key,
        value: valPart.trim(),
        rawLine: raw,
        lineNumber: lineNum,
        quoted: 'none',
        hasExportPrefix,
      });
    }
  }

  return { entries, invalidLines };
}

export function computeEnvDiff(leftText: string, rightText: string): EnvDiffRow[] {
  const leftParsed = parseEnvFile(leftText);
  const rightParsed = parseEnvFile(rightText);

  const leftMap = new Map<string, EnvEntry>();
  const rightMap = new Map<string, EnvEntry>();
  for (const e of leftParsed.entries) leftMap.set(e.key, e);
  for (const e of rightParsed.entries) rightMap.set(e.key, e);

  const allKeys = Array.from(new Set([...leftMap.keys(), ...rightMap.keys()])).sort();
  const rows: EnvDiffRow[] = [];

  for (const key of allKeys) {
    const l = leftMap.get(key);
    const r = rightMap.get(key);
    let kind: EnvDiffKind = 'unchanged';
    if (!l && r) kind = 'added';
    else if (l && !r) kind = 'removed';
    else if (l && r && l.value !== r.value) kind = 'changed';

    rows.push({
      key,
      kind,
      leftValue: l?.value,
      rightValue: r?.value,
      leftLine: l?.lineNumber,
      rightLine: r?.lineNumber,
      isSensitive: isSensitiveEnvKey(key),
    });
  }
  return rows;
}

export function lintEnvFile(
  content: string,
  opts: { environment?: EnvStage; exampleContent?: string; remotePath?: string } = {},
): EnvLintIssue[] {
  const issues: EnvLintIssue[] = [];
  if (opts.remotePath && isWebrootExposedEnvPath(opts.remotePath)) {
    issues.push({
      severity: 'error',
      code: 'WEBROOT_EXPOSURE',
      message: `Bahaya! File ${opts.remotePath} berada di dalam folder publik (webroot) dan rawan terbaca dari internet.`,
    });
  }

  const parsed = parseEnvFile(content);
  for (const inv of parsed.invalidLines) {
    issues.push({
      severity: 'warn',
      code: 'INVALID_LINE',
      lineNumber: inv.lineNumber,
      message: `Baris ${inv.lineNumber} tidak sesuai format KEY=VALUE.`,
    });
  }

  const seen = new Map<string, number>();
  for (const e of parsed.entries) {
    if (seen.has(e.key)) {
      issues.push({
        severity: 'warn',
        code: 'DUPLICATE_KEY',
        lineNumber: e.lineNumber,
        key: e.key,
        message: `Key duplikat "${e.key}" (sebelumnya di baris ${seen.get(e.key)}).`,
      });
    } else {
      seen.set(e.key, e.lineNumber);
    }

    const eqIdx = e.rawLine.indexOf('=');
    if (eqIdx > 0) {
      const before = e.rawLine[eqIdx - 1];
      const after = e.rawLine[eqIdx + 1];
      if (before === ' ' || before === '\t' || after === ' ' || after === '\t') {
        issues.push({
          severity: 'info',
          code: 'SPACE_AROUND_EQ',
          lineNumber: e.lineNumber,
          key: e.key,
          message: `Ada spasi di sekitar "=" pada "${e.key}". Beberapa parser shell/docker menolak ini.`,
        });
      }
    }

    if (e.quoted === 'none' && /\s/.test(e.value)) {
      issues.push({
        severity: 'warn',
        code: 'UNQUOTED_SPACE',
        lineNumber: e.lineNumber,
        key: e.key,
        message: `Nilai "${e.key}" mengandung spasi tanpa tanda kutip.`,
      });
    }

    if (e.value === '') {
      issues.push({
        severity: 'info',
        code: 'EMPTY_VALUE',
        lineNumber: e.lineNumber,
        key: e.key,
        message: `Key "${e.key}" bernilai kosong.`,
      });
    }

    if (opts.environment === 'production') {
      const upperKey = e.key.toUpperCase();
      const lowerVal = e.value.toLowerCase();
      if ((upperKey === 'APP_DEBUG' || upperKey === 'DEBUG') && (lowerVal === 'true' || lowerVal === '1')) {
        issues.push({
          severity: 'error',
          code: 'PROD_DEBUG_ENABLED',
          lineNumber: e.lineNumber,
          key: e.key,
          message: `${e.key}=${e.value} aktif pada environment production! Matikan untuk mencegah kebocoran stack trace.`,
        });
      }
      if (upperKey === 'NODE_ENV' && lowerVal === 'development') {
        issues.push({
          severity: 'warn',
          code: 'PROD_DEBUG_ENABLED',
          lineNumber: e.lineNumber,
          key: e.key,
          message: 'NODE_ENV=development terdeteksi pada environment production.',
        });
      }
    }
  }

  if (opts.exampleContent) {
    const ex = parseEnvFile(opts.exampleContent);
    for (const exEntry of ex.entries) {
      if (!seen.has(exEntry.key)) {
        issues.push({
          severity: 'warn',
          code: 'MISSING_FROM_EXAMPLE',
          key: exEntry.key,
          message: `Key "${exEntry.key}" ada di .env.example tetapi belum ada di file ini.`,
        });
      }
    }
  }

  return issues;
}

/**
 * Formats ONLY lint issue metadata (never secret values) for AI Copilot analysis.
 */
export function buildSafeAiEnvLintPrompt(remotePath: string, issues: EnvLintIssue[]): string {
  const lines = issues.map((i) => `- [${i.severity.toUpperCase()}] ${i.code}${i.key ? ` (${i.key})` : ''}: ${i.message}`);
  return `Berikan saran perbaikan konfigurasi untuk file ${remotePath} berdasarkan hasil audit statis berikut (nilai rahasia sengaja tidak dikirim):\n\n${lines.join('\n')}`;
}

export const DEFAULT_ENV_SCAN_ROOTS = ['/var/www', '/srv', '/opt', '/app', '/root', '/home'];

export function buildDetectEnvFilesCommand(knownPaths: string[] = [], useSudo = false): string {
  const s = useSudo ? 'sudo -n ' : '';
  const searchRoots = Array.from(
    new Set([...DEFAULT_ENV_SCAN_ROOTS, ...knownPaths.filter((p) => isValidRemoteAbsPath(p))]),
  );
  const quoted = searchRoots.map((p) => shellQuote(p)).join(' ');
  return [
    'export LC_ALL=C',
    `for _r in ${quoted}; do`,
    `  if ${s}test -d "$_r" 2>/dev/null; then`,
    `    ${s}find "$_r" -maxdepth 4 \\( -name node_modules -o -name .git -o -name .cache -o -name .npm -o -name .bun -o -name .cargo -o -name .venv -o -name vendor -o -name .nuxt -o -name .output -o -name dist \\) -prune -o -type f \\( -name '.env' -o -name '.env.*' \\) ! -name '*.example' ! -name '*.sample' ! -name '*.dist' ! -name '*.template' ! -name '*.boba.bak*' -print 2>/dev/null`,
    `  elif ${s}test -f "$_r" 2>/dev/null; then`,
    `    echo "$_r"`,
    `  fi`,
    'done | sort -u | head -n 120',
  ].join('\n');
}

export function buildReadEnvPairCommand(
  envPath: string,
  opts: { examplePath?: string; useSudo?: boolean; nonce?: string } = {},
): string {
  if (!isValidRemoteAbsPath(envPath)) throw new Error('Path .env tidak valid.');
  const s = opts.useSudo ? 'sudo -n ' : '';
  const nonce = opts.nonce && /^[a-zA-Z0-9_]+$/.test(opts.nonce) ? opts.nonce : createSafeNonce('envr');
  const qEnv = shellQuote(envPath);
  const inferredExample = opts.examplePath && isValidRemoteAbsPath(opts.examplePath)
    ? opts.examplePath
    : `${envPath}.example`;
  const qEx = shellQuote(inferredExample);
  return [
    'set -u',
    'command -v base64 >/dev/null 2>&1 || { echo "BASE64_MISSING"; exit 1; }',
    `echo "---NONCE:${nonce}---"`,
    `if ${s}test -d ${qEnv}; then`,
    '  echo "ENV_IS_DIR=1"',
    '  exit 0',
    'fi',
    `if ${s}test -f ${qEnv}; then`,
    `  _sz="$(${s}wc -c ${qEnv} | awk '{print $1}')"`,
    `  echo "ENV_EXISTS=1"`,
    `  echo "ENV_SIZE=$_sz"`,
    `  echo "ENV_MODE=$(${s}stat -c '%a' ${qEnv} 2>/dev/null || echo 600)"`,
    `  if [ "$_sz" -gt ${MAX_ENV_FILE_BYTES} ]; then echo "ENV_TRUNC=1"; else echo "ENV_TRUNC=0"; echo "---ENV_B64_${nonce}---"; ${s}base64 ${qEnv} | tr -d '\\r\\n'; echo ""; echo "---ENV_END_${nonce}---"; fi`,
    'else',
    '  echo "ENV_EXISTS=0"',
    'fi',
    `_ex=${qEx}`,
    `if ! ${s}test -f "$_ex"; then`,
    `  _dir_ex="$(dirname ${qEnv})/.env.example"`,
    `  if ${s}test -f "$_dir_ex"; then _ex="$_dir_ex"; fi`,
    'fi',
    `if ${s}test -f "$_ex"; then`,
    `  _esz="$(${s}wc -c "$_ex" | awk '{print $1}')"`,
    `  if [ "$_esz" -le ${MAX_ENV_FILE_BYTES} ]; then echo "---EX_B64_${nonce}---"; ${s}base64 "$_ex" | tr -d '\\r\\n'; echo ""; echo "---EX_END_${nonce}---"; fi`,
    'fi',
  ].join('\n');
}

function decodeBase64Utf8(b64: string): string {
  const clean = b64.replace(/\s+/g, '');
  if (!clean) return '';
  if (typeof Buffer !== 'undefined') {
    return Buffer.from(clean, 'base64').toString('utf8');
  }
  const binary = atob(clean);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
  return new TextDecoder().decode(bytes);
}

export function parseReadEnvPairOutput(raw: string): {
  isDir: boolean;
  exists: boolean;
  truncated: boolean;
  mode: string;
  content: string;
  exampleContent: string;
} {
  const isDir = /^ENV_IS_DIR=1$/m.test(raw);
  const exists = /^ENV_EXISTS=1$/m.test(raw);
  const truncated = /^ENV_TRUNC=1$/m.test(raw);
  const mode = raw.match(/^ENV_MODE=([0-7]{3,4})$/m)?.[1] || '600';
  const nonce = raw.match(/---NONCE:([a-zA-Z0-9_]+)---/)?.[1] || '';
  const grab = (prefix: string) => {
    if (!nonce) return '';
    const startTok = `---${prefix}_B64_${nonce}---`;
    const endTok = `---${prefix}_END_${nonce}---`;
    const s = raw.indexOf(startTok);
    if (s === -1) return '';
    const e = raw.indexOf(endTok, s + startTok.length);
    if (e === -1) return '';
    return decodeBase64Utf8(raw.slice(s + startTok.length, e));
  };
  return {
    isDir,
    exists: !isDir && exists,
    truncated: !isDir && truncated,
    mode,
    content: !isDir && exists && !truncated ? grab('ENV') : '',
    exampleContent: !isDir ? grab('EX') : '',
  };
}

/**
 * Atomically writes a `.env` file via chunked base64 staging with `umask 077`,
 * creates a `0600` backup (`<path>.boba.bak.<ts>`), and preserves existing mode & owner.
 */
export function buildWriteEnvAtomicCommand(
  envPath: string,
  content: string,
  opts: { useSudo?: boolean; createBackup?: boolean; restartHint?: string } = {},
): string {
  if (!isValidRemoteAbsPath(envPath)) throw new Error('Path .env tidak valid.');
  const normalized = normalizeLineEndings(content);
  const byteLen = new TextEncoder().encode(normalized).length;
  if (byteLen > MAX_ENV_FILE_BYTES) {
    throw new Error(`Ukuran file .env (${byteLen} byte) melebihi batas 128 KB.`);
  }
  const s = opts.useSudo ? 'sudo -n ' : '';
  const qPath = shellQuote(envPath);
  const b64 = encodeUtf8Base64(normalized);
  const chunks = splitBase64Chunks(b64);

  const lines: string[] = [
    'set -eu',
    'umask 077',
    `command -v base64 >/dev/null 2>&1 || { echo "BASE64_MISSING"; exit 1; }`,
    `_target=${qPath}`,
    `_dir="$(dirname "$_target")"`,
    `${s}mkdir -p "$_dir"`,
    '_mode="600"',
    '_owner=""',
    `if ${s}test -f "$_target"; then`,
    `  _mode="$(${s}stat -c '%a' "$_target" 2>/dev/null || echo 600)"`,
    `  _owner="$(${s}stat -c '%u:%g' "$_target" 2>/dev/null || echo '')"`,
    opts.createBackup !== false
      ? `  _bak="\${_target}.boba.bak.$(date -u +%Y%m%d%H%M%S)"; ${s}cp -p "$_target" "$_bak" && ${s}chmod 600 "$_bak"`
      : '  :',
    'fi',
    `_b64tmp="$(${s}mktemp)"`,
    `_outtmp="$(${s}mktemp "$_dir/.boba-env-XXXXXX")"`,
    `cleanup() { ${s}rm -f "$_b64tmp" "$_outtmp" 2>/dev/null || true; }`,
    'trap cleanup EXIT',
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
    `${s}sh -c 'base64 -d "$1" > "$2"' _ "$_b64tmp" "$_outtmp"`,
    `${s}chmod "$_mode" "$_outtmp" || ${s}chmod 600 "$_outtmp"`,
    `if [ -n "$_owner" ] && [ "$(id -u)" = "0" -o -n "${s.trim()}" ]; then ${s}chown "$_owner" "$_outtmp" 2>/dev/null || true; fi`,
    `${s}mv -f "$_outtmp" "$_target"`,
    'echo "ENV_SAVED"',
  );

  if (opts.restartHint) {
    const [kind, val] = opts.restartHint.split(':');
    if (kind === 'pm2' && val && /^[a-zA-Z0-9._-]+$/.test(val)) {
      lines.push(`pm2 reload ${shellQuote(val)} 2>&1 || echo "RESTART_FAILED"`);
    } else if (kind === 'systemd' && val && /^[a-zA-Z0-9_@.\-:]+$/.test(val)) {
      lines.push(`${s}systemctl restart ${shellQuote(val)} 2>&1 || echo "RESTART_FAILED"`);
    }
  }
  return lines.join('\n');
}

export async function sha256Hex(text: string): Promise<string> {
  const data = new TextEncoder().encode(text);
  if (typeof globalThis.crypto !== 'undefined' && globalThis.crypto.subtle) {
    const digest = await globalThis.crypto.subtle.digest('SHA-256', data);
    return Array.from(new Uint8Array(digest))
      .map((b) => b.toString(16).padStart(2, '0'))
      .join('');
  }
  return `len_${data.length}`;
}
