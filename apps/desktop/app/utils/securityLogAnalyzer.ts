import {
  shellQuote,
  isValidIpv6Address,
  isValidStrictCidrOrIp,
  isValidRemoteAbsPath,
  createSafeNonce,
} from './shellSafe.ts';
import { sanitizeLogsForAi } from './logSanitizer.ts';
import { isValidJailName } from './fail2banManager.ts';

export type SecurityLogSource =
  | 'ssh_auth'
  | 'web_access'
  | 'web_error'
  | 'fail2ban'
  | 'ufw'
  | 'kernel';

export type SecuritySeverity = 'info' | 'low' | 'medium' | 'high' | 'critical';
export type TimeWindowPreset = '1h' | '24h' | '7d';

export interface SecurityEvent {
  id: string;
  timestamp: string;
  epochMs: number;
  source: SecurityLogSource;
  severity: SecuritySeverity;
  ip?: string;
  username?: string;
  method?: string;
  path?: string;
  statusCode?: number;
  jail?: string;
  action: string;
  rawLine: string;
}

export interface AttackerIpSummary {
  ip: string;
  isPrivate: boolean;
  isLoopback: boolean;
  isCurrentClient: boolean;
  totalEvents: number;
  sshFailed: number;
  sshAccepted: number;
  webProbes: number;
  web4xx5xx: number;
  ufwBlocks: number;
  triedUsers: string[];
  topPaths: string[];
  firstSeen: string;
  lastSeen: string;
  threatScore: number;
  f2bBannedJails: string[];
  f2bWhitelisted: boolean;
  ufwBlocked: boolean;
}

export interface WebPathSummary {
  path: string;
  count: number;
  statusCounts: Record<number, number>;
  uniqueIps: number;
  isKnownProbe: boolean;
}

export interface SecurityLogAnalysis {
  clientIp: string;
  fail2banInstalled: boolean;
  ufwActive: boolean;
  activeJails: string[];
  sourcesAvailable: Record<SecurityLogSource, boolean>;
  events: SecurityEvent[];
  topAttackers: AttackerIpSummary[];
  successfulLogins: SecurityEvent[];
  topWebPaths: WebPathSummary[];
  criticalSystemEvents: SecurityEvent[];
  totalBannedInFail2ban: number;
  suggestedF2bPresets: string[];
  summary: {
    totalEvents: number;
    sshFailedCount: number;
    sshAcceptedCount: number;
    webErrorCount: number;
    probeCount: number;
    oomCount: number;
    unblockedHighRiskIps: number;
  };
  warnings: string[];
}

export interface CollectOptions {
  timeWindow: TimeWindowPreset;
  maxLines?: number;
  useSudo?: boolean;
  customWebAccessPath?: string;
  customWebErrorPath?: string;
  nonce?: string;
}

const KNOWN_PROBE_PATTERNS: RegExp[] = [
  /\/\.env(?:\.|$|\/|\?)/i,
  /\/\.git(?:\/|$)/i,
  /\/\.aws(?:\/|$)/i,
  /\/wp-login\.php/i,
  /\/wp-admin(?:\/|$)/i,
  /\/xmlrpc\.php/i,
  /\/phpmyadmin(?:\/|$)/i,
  /\/pma(?:\/|$)/i,
  /\/adminer(?:\.php|\/|$)/i,
  /\/vendor\/phpunit/i,
  /\/cgi-bin\//i,
  /\/eval-stdin\.php/i,
  /\/actuator(?:\/|$)/i,
  /\/solr(?:\/|$)/i,
  /\/\.well-known\/(?!acme-challenge)/i,
  /\/(?:shell|webshell|cmd|config\.bak|backup\.zip|db\.sql)/i,
  /\.\.\//,
  /%2e%2e/i,
];

const MONTHS: Record<string, number> = {
  jan: 0, feb: 1, mar: 2, apr: 3, may: 4, jun: 5,
  jul: 6, aug: 7, sep: 8, oct: 9, nov: 10, dec: 11,
};

function truncateRawLine(line: string, maxLen = 500): string {
  const clean = line.replace(/\r/g, '');
  return clean.length > maxLen ? `${clean.slice(0, maxLen)}...` : clean;
}

export function redactQuerySecrets(rawPath: string): string {
  if (!rawPath) return '';
  return rawPath.replace(
    /([?&](?:token|password|passwd|pwd|secret|api_?key|access_?token|refresh_?token|auth|key|signature|sig)=)([^&#\s]*)/gi,
    '$1***',
  );
}

export function isKnownProbePath(path: string): boolean {
  if (!path) return false;
  return KNOWN_PROBE_PATTERNS.some((re) => re.test(path));
}

export function normalizeExtractedIp(rawIp: string): string {
  const v = String(rawIp ?? '').trim();
  const mapped = v.match(/^::ffff:(\d{1,3}(?:\.\d{1,3}){3})$/i);
  if (mapped && isValidStrictCidrOrIp(mapped[1]!)) {
    return mapped[1]!;
  }
  return v;
}

export function isValidIpAddress(ip: string): boolean {
  const v = normalizeExtractedIp(ip);
  if (!v || v.includes('/')) return false;
  return isValidStrictCidrOrIp(v);
}

export function isLoopbackIp(ip: string): boolean {
  const v = ip.trim().toLowerCase();
  return v === '::1' || v === '0:0:0:0:0:0:0:1' || v.startsWith('127.');
}

function parseIpv4Int(ip: string): number | null {
  const parts = ip.trim().split('.');
  if (parts.length !== 4) return null;
  let num = 0;
  for (const p of parts) {
    if (!/^\d{1,3}$/.test(p)) return null;
    const n = Number(p);
    if (n < 0 || n > 255) return null;
    num = (num << 8) | n;
  }
  return num >>> 0;
}

function parseIpv6BigInt(ip: string): bigint | null {
  const clean = ip.trim().toLowerCase();
  if (!isValidIpv6Address(clean)) return null;
  const halves = clean.split('::');
  const left = halves[0] ? halves[0].split(':') : [];
  const right = halves.length === 2 && halves[1] ? halves[1].split(':') : [];
  const missing = halves.length === 2 ? 8 - (left.length + right.length) : 0;
  if (missing < 0) return null;
  const full = [...left, ...new Array<string>(missing).fill('0'), ...right];
  if (full.length !== 8) return null;
  let out = 0n;
  for (const group of full) {
    out = (out << 16n) | BigInt(parseInt(group, 16));
  }
  return out;
}

export function isIpInCidr(ip: string, cidrOrIp: string): boolean {
  const candidate = ip.trim().toLowerCase();
  const entry = cidrOrIp.trim().toLowerCase();
  if (!candidate || !entry) return false;
  if (!entry.includes('/')) {
    const ip4a = parseIpv4Int(candidate);
    const ip4b = parseIpv4Int(entry);
    if (ip4a !== null && ip4b !== null) return ip4a === ip4b;
    const ip6a = parseIpv6BigInt(candidate);
    const ip6b = parseIpv6BigInt(entry);
    if (ip6a !== null && ip6b !== null) return ip6a === ip6b;
    return false;
  }
  const [net, prefixStr] = entry.split('/');
  if (!net || !prefixStr || !/^\d{1,3}$/.test(prefixStr)) return false;
  const prefix = Number(prefixStr);

  const ip4 = parseIpv4Int(candidate);
  const net4 = parseIpv4Int(net);
  if (ip4 !== null && net4 !== null) {
    if (prefix < 0 || prefix > 32) return false;
    if (prefix === 0) return true;
    const mask = (0xffffffff << (32 - prefix)) >>> 0;
    return (ip4 & mask) === (net4 & mask);
  }

  const ip6 = parseIpv6BigInt(candidate);
  const net6 = parseIpv6BigInt(net);
  if (ip6 !== null && net6 !== null) {
    if (prefix < 0 || prefix > 128) return false;
    if (prefix === 0) return true;
    const shift = BigInt(128 - prefix);
    return (ip6 >> shift) === (net6 >> shift);
  }
  return false;
}

export function isPrivateIp(ip: string): boolean {
  const v = ip.trim().toLowerCase();
  if (isLoopbackIp(v)) return true;
  if (
    isIpInCidr(v, '10.0.0.0/8') ||
    isIpInCidr(v, '172.16.0.0/12') ||
    isIpInCidr(v, '192.168.0.0/16') ||
    isIpInCidr(v, '169.254.0.0/16') ||
    isIpInCidr(v, '100.64.0.0/10')
  ) {
    return true;
  }
  if (isValidIpv6Address(v)) {
    return isIpInCidr(v, 'fc00::/7') || isIpInCidr(v, 'fe80::/10');
  }
  return false;
}

export function isProtectedFromBlock(
  ip: string,
  clientIp: string,
  whitelisted = false,
): { protected: boolean; reason?: string } {
  if (!isValidIpAddress(ip)) return { protected: true, reason: 'Alamat IP tidak valid.' };
  if (isLoopbackIp(ip)) return { protected: true, reason: 'IP loopback lokal tidak boleh diblokir.' };
  if (clientIp && isIpInCidr(ip, clientIp)) {
    return { protected: true, reason: 'Ini adalah IP koneksi SSH Anda saat ini (anti-lockout).' };
  }
  if (whitelisted) {
    return { protected: true, reason: 'IP ini terdaftar di whitelist ignoreip Fail2ban.' };
  }
  return { protected: false };
}

export function parseLogTimestamp(raw: string, nowMs = Date.now()): { timestamp: string; epochMs: number } {
  const s = raw.trim();
  // RFC3339 / ISO-8601 (Ubuntu 24.04 rsyslog, journalctl -o short-iso)
  const isoMatch = s.match(/^(\d{4}-\d{2}-\d{2}[T ]\d{2}:\d{2}:\d{2}(?:[.,]\d+)?(?:Z|[+-]\d{2}:?\d{2})?)/);
  if (isoMatch) {
    const normalized = isoMatch[1]!.replace(',', '.').replace(' ', 'T');
    const parsed = Date.parse(normalized);
    if (Number.isFinite(parsed)) {
      return { timestamp: isoMatch[1]!.replace(',', '.'), epochMs: parsed };
    }
  }
  // Nginx / Apache CLF: 02/Jan/2027:14:00:00 +0700
  const clfMatch = s.match(/^(\d{1,2})\/([A-Za-z]{3})\/(\d{4}):(\d{2}):(\d{2}):(\d{2})(?:\s+([+-]\d{4}))?/);
  if (clfMatch) {
    const mon = MONTHS[clfMatch[2]!.toLowerCase()];
    if (mon !== undefined) {
      const dd = clfMatch[1]!.padStart(2, '0');
      const mm = String(mon + 1).padStart(2, '0');
      const tz = clfMatch[7]
        ? `${clfMatch[7].slice(0, 3)}:${clfMatch[7].slice(3)}`
        : 'Z';
      const iso = `${clfMatch[3]}-${mm}-${dd}T${clfMatch[4]}:${clfMatch[5]}:${clfMatch[6]}${tz}`;
      const parsed = Date.parse(iso);
      if (Number.isFinite(parsed)) {
        return { timestamp: iso, epochMs: parsed };
      }
    }
  }
  // Classic syslog: Jan  2 14:00:00 (infer year, wrap Dec -> Jan)
  const sysMatch = s.match(/^([A-Za-z]{3})\s+(\d{1,2})\s+(\d{2}):(\d{2}):(\d{2})/);
  if (sysMatch) {
    const mon = MONTHS[sysMatch[1]!.toLowerCase()];
    if (mon !== undefined) {
      const ref = new Date(nowMs);
      let year = ref.getUTCFullYear();
      const candidate = Date.UTC(year, mon, Number(sysMatch[2]), Number(sysMatch[3]), Number(sysMatch[4]), Number(sysMatch[5]));
      if (candidate > nowMs + 2 * 24 * 3600 * 1000) {
        year -= 1;
      }
      const finalMs = Date.UTC(year, mon, Number(sysMatch[2]), Number(sysMatch[3]), Number(sysMatch[4]), Number(sysMatch[5]));
      return { timestamp: new Date(finalMs).toISOString().slice(0, 19).replace('T', ' '), epochMs: finalMs };
    }
  }
  return { timestamp: '', epochMs: 0 };
}

export function buildSecurityLogCollectCommand(opts: CollectOptions): string {
  const allowedLines = [1000, 2000, 5000];
  const maxLines = allowedLines.includes(Number(opts.maxLines)) ? Number(opts.maxLines) : 2000;
  const nonce = opts.nonce && /^[a-zA-Z0-9_]+$/.test(opts.nonce) ? opts.nonce : createSafeNonce('seclog');
  const sinceArg =
    opts.timeWindow === '1h' ? '1 hour ago' : opts.timeWindow === '7d' ? '7 days ago' : '24 hours ago';
  const s = opts.useSudo ? 'sudo -n ' : '';

  const customAccess =
    opts.customWebAccessPath && isValidRemoteAbsPath(opts.customWebAccessPath)
      ? shellQuote(opts.customWebAccessPath)
      : '';
  const customError =
    opts.customWebErrorPath && isValidRemoteAbsPath(opts.customWebErrorPath)
      ? shellQuote(opts.customWebErrorPath)
      : '';

  const endMarker = `__END_${nonce}__`;
  return [
    'export LC_ALL=C',
    `echo "---NONCE:${nonce}---"`,
    `echo "---CLIENT_IP_${nonce}---"`,
    `printf '%s\\n' "\${SSH_CLIENT%% *}"`,
    `echo "${endMarker}"`,
    `echo "---AUTH_${nonce}---"`,
    `if ${s}test -r /var/log/auth.log 2>/dev/null; then ${s}tail -n ${maxLines} /var/log/auth.log 2>/dev/null; ` +
      `elif ${s}test -r /var/log/secure 2>/dev/null; then ${s}tail -n ${maxLines} /var/log/secure 2>/dev/null; ` +
      `elif command -v journalctl >/dev/null 2>&1; then ${s}journalctl -u ssh -u sshd --since ${shellQuote(sinceArg)} -n ${maxLines} --no-pager -o short-iso 2>/dev/null; fi`,
    `echo "${endMarker}"`,
    `echo "---NGINX_ACCESS_${nonce}---"`,
    customAccess
      ? `if ${s}test -r ${customAccess} 2>/dev/null; then ${s}tail -n ${maxLines} ${customAccess} 2>/dev/null; fi`
      : `if ${s}test -r /var/log/nginx/access.log 2>/dev/null; then ${s}tail -n ${maxLines} /var/log/nginx/access.log 2>/dev/null; fi`,
    `echo "${endMarker}"`,
    `echo "---NGINX_ERROR_${nonce}---"`,
    customError
      ? `if ${s}test -r ${customError} 2>/dev/null; then ${s}tail -n ${maxLines} ${customError} 2>/dev/null; fi`
      : `if ${s}test -r /var/log/nginx/error.log 2>/dev/null; then ${s}tail -n ${maxLines} /var/log/nginx/error.log 2>/dev/null; fi`,
    `echo "${endMarker}"`,
    `echo "---APACHE_ACCESS_${nonce}---"`,
    `if ${s}test -r /var/log/apache2/access.log 2>/dev/null; then ${s}tail -n ${maxLines} /var/log/apache2/access.log 2>/dev/null; ` +
      `elif ${s}test -r /var/log/httpd/access_log 2>/dev/null; then ${s}tail -n ${maxLines} /var/log/httpd/access_log 2>/dev/null; fi`,
    `echo "${endMarker}"`,
    `echo "---FAIL2BAN_LOG_${nonce}---"`,
    `if ${s}test -r /var/log/fail2ban.log 2>/dev/null; then ${s}tail -n ${maxLines} /var/log/fail2ban.log 2>/dev/null; fi`,
    `echo "${endMarker}"`,
    `echo "---FAIL2BAN_STATUS_${nonce}---"`,
    `if command -v fail2ban-client >/dev/null 2>&1; then ` +
      `echo "__F2B_INSTALLED__"; ` +
      `_jlist="$(${s}fail2ban-client status 2>/dev/null | awk -F'Jail list:' 'NF>1{print $2}' | tr ',' ' ')"; ` +
      `for _j in $_jlist; do echo "__JAIL:$_j__"; ${s}fail2ban-client status "$_j" 2>/dev/null; ${s}fail2ban-client get "$_j" ignoreip 2>/dev/null | sed 's/^/__IGNORE:/'; done; ` +
      `fi`,
    `echo "${endMarker}"`,
    `echo "---UFW_STATUS_${nonce}---"`,
    `if command -v ufw >/dev/null 2>&1; then ${s}ufw status 2>/dev/null; fi`,
    `echo "${endMarker}"`,
    `echo "---KERNEL_${nonce}---"`,
    `if command -v journalctl >/dev/null 2>&1 && [ -d /run/systemd/system ]; then ${s}journalctl -k --since ${shellQuote(sinceArg)} -n ${Math.min(maxLines, 1000)} --no-pager -o short-iso 2>/dev/null; ` +
      `elif ${s}test -r /var/log/ufw.log 2>/dev/null; then ${s}tail -n ${Math.min(maxLines, 1000)} /var/log/ufw.log 2>/dev/null; ` +
      `elif ${s}test -r /var/log/kern.log 2>/dev/null; then ${s}tail -n ${Math.min(maxLines, 1000)} /var/log/kern.log 2>/dev/null; ` +
      `elif command -v dmesg >/dev/null 2>&1; then ${s}dmesg 2>/dev/null | tail -n 500; fi`,
    `echo "${endMarker}"`,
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
  return raw.slice(from, end).replace(/^\r?\n/, '').replace(/\r?\n$/, '');
}

let eventCounter = 0;
function nextEventId(prefix: string): string {
  eventCounter += 1;
  return `${prefix}_${eventCounter}`;
}

export function parseSshAuthLine(line: string, nowMs = Date.now()): SecurityEvent | null {
  const raw = truncateRawLine(line);
  if (!raw || !/sshd|ssh/i.test(raw)) return null;
  const { timestamp, epochMs } = parseLogTimestamp(raw, nowMs);

  // Accepted publickey/password for USER from IP port PORT
  const accMatch = raw.match(/Accepted\s+(publickey|password|keyboard-interactive[^\s]*)\s+for\s+(?:invalid user\s+)?([^\s]+)\s+from\s+([0-9a-fA-F.:]+)\s+port/i);
  if (accMatch) {
    const ip = normalizeExtractedIp(accMatch[3]!);
    if (!isValidIpAddress(ip)) return null;
    const method = accMatch[1]!.toLowerCase();
    return {
      id: nextEventId('auth'),
      timestamp,
      epochMs,
      source: 'ssh_auth',
      severity: method === 'password' ? 'medium' : 'info',
      ip,
      username: accMatch[2]!,
      method,
      action: 'ssh_accepted',
      rawLine: raw,
    };
  }

  // Failed password for [invalid user] USER from IP port PORT
  const failMatch = raw.match(/Failed\s+(?:password|publickey|none)\s+for\s+(invalid user\s+)?([^\s]+)\s+from\s+([0-9a-fA-F.:]+)\s+port/i);
  if (failMatch) {
    const ip = normalizeExtractedIp(failMatch[3]!);
    if (!isValidIpAddress(ip)) return null;
    return {
      id: nextEventId('auth'),
      timestamp,
      epochMs,
      source: 'ssh_auth',
      severity: failMatch[1] ? 'high' : 'medium',
      ip,
      username: failMatch[2]!,
      action: failMatch[1] ? 'invalid_user' : 'ssh_failed',
      rawLine: raw,
    };
  }

  // Invalid user USER from IP
  const invMatch = raw.match(/Invalid user\s+([^\s]+)\s+from\s+([0-9a-fA-F.:]+)/i);
  if (invMatch) {
    const ip = normalizeExtractedIp(invMatch[2]!);
    if (!isValidIpAddress(ip)) return null;
    return {
      id: nextEventId('auth'),
      timestamp,
      epochMs,
      source: 'ssh_auth',
      severity: 'high',
      ip,
      username: invMatch[1]!,
      action: 'invalid_user',
      rawLine: raw,
    };
  }

  // Connection closed/reset by authenticating/invalid user ... preauth
  const preMatch = raw.match(/(?:Connection closed|Disconnected|Received disconnect)\s+(?:by|from)\s+(?:authenticating user\s+([^\s]+)\s+|invalid user\s+([^\s]+)\s+)?([0-9a-fA-F.:]+)\s+port.*preauth/i);
  if (preMatch) {
    const ip = normalizeExtractedIp(preMatch[3]!);
    if (!isValidIpAddress(ip)) return null;
    return {
      id: nextEventId('auth'),
      timestamp,
      epochMs,
      source: 'ssh_auth',
      severity: 'low',
      ip,
      username: preMatch[1] || preMatch[2] || undefined,
      action: 'ssh_preauth_drop',
      rawLine: raw,
    };
  }

  return null;
}

export function parseWebAccessLine(line: string, nowMs = Date.now()): SecurityEvent | null {
  const raw = truncateRawLine(line);
  const m = raw.match(/^([0-9a-fA-F.:]+)\s+\S+\s+\S+\s+\[([^\]]+)\]\s+"([A-Z]+)\s+(\S+)(?:\s+HTTP\/[0-9.]+)?"\s+(\d{3})\b/);
  if (!m) return null;
  const ip = normalizeExtractedIp(m[1]!);
  if (!isValidIpAddress(ip)) return null;
  const { timestamp, epochMs } = parseLogTimestamp(m[2]!, nowMs);
  const method = m[3]!;
  const safePath = redactQuerySecrets(m[4]!);
  const statusCode = Number(m[5]!);
  const probe = isKnownProbePath(safePath);

  if (!probe && statusCode < 400) return null;

  const is5xx = statusCode >= 500;
  return {
    id: nextEventId('web'),
    timestamp,
    epochMs,
    source: 'web_access',
    severity: probe ? 'high' : (is5xx ? 'medium' : 'low'),
    ip,
    method,
    path: safePath.length > 180 ? `${safePath.slice(0, 180)}...` : safePath,
    statusCode,
    action: probe ? 'web_probe' : (is5xx ? 'web_5xx' : 'web_4xx'),
    rawLine: redactQuerySecrets(raw),
  };
}

export function parseWebErrorLine(line: string, nowMs = Date.now()): SecurityEvent | null {
  const raw = truncateRawLine(line);
  if (!raw) return null;
  const isCritical = /upstream timed out|connect\(\) failed|502|504|500|crit|emerg|alert/i.test(raw);
  if (!isCritical) return null;
  const { timestamp, epochMs } = parseLogTimestamp(raw.replace(/^(\d{4})\/(\d{2})\/(\d{2}) /, '$1-$2-$3 '), nowMs);
  const clientMatch = raw.match(/client:\s*([0-9a-fA-F.:]+)/i);
  const normClient = clientMatch ? normalizeExtractedIp(clientMatch[1]!) : '';
  const ip = normClient && isValidIpAddress(normClient) ? normClient : undefined;
  const reqMatch = raw.match(/request:\s*"[A-Z]+\s+(\S+)/i);
  return {
    id: nextEventId('weberr'),
    timestamp,
    epochMs,
    source: 'web_error',
    severity: /emerg|crit|alert/i.test(raw) ? 'critical' : 'medium',
    ip,
    path: reqMatch ? redactQuerySecrets(reqMatch[1]!) : undefined,
    action: 'web_error',
    rawLine: redactQuerySecrets(raw),
  };
}

export function parseFail2banLogLine(line: string, nowMs = Date.now()): SecurityEvent | null {
  const raw = truncateRawLine(line);
  const m = raw.match(/^(\d{4}-\d{2}-\d{2}\s+\d{2}:\d{2}:\d{2}[.,]\d+)\s+fail2ban\.actions[^\n]*\[([^\]]+)\]\s+(Ban|Unban|Restore Ban)\s+([0-9a-fA-F.:]+)/i);
  if (!m || !isValidIpAddress(m[4]!)) return null;
  const { timestamp, epochMs } = parseLogTimestamp(m[1]!, nowMs);
  const verb = m[3]!.toLowerCase();
  const isBan = verb.includes('ban') && verb !== 'unban';
  return {
    id: nextEventId('f2b'),
    timestamp,
    epochMs,
    source: 'fail2ban',
    severity: isBan ? 'medium' : 'info',
    jail: m[2]!.trim(),
    ip: m[4]!,
    action: isBan ? 'f2b_ban' : 'f2b_unban',
    rawLine: raw,
  };
}

export function parseUfwBlockLine(line: string, nowMs = Date.now()): SecurityEvent | null {
  const raw = truncateRawLine(line);
  if (!raw.includes('[UFW BLOCK]')) return null;
  const srcMatch = raw.match(/\bSRC=([0-9a-fA-F.:]+)/);
  if (!srcMatch || !isValidIpAddress(srcMatch[1]!)) return null;
  const dptMatch = raw.match(/\bDPT=(\d{1,5})/);
  const { timestamp, epochMs } = parseLogTimestamp(raw, nowMs);
  return {
    id: nextEventId('ufw'),
    timestamp,
    epochMs,
    source: 'ufw',
    severity: 'low',
    ip: srcMatch[1]!,
    path: dptMatch ? `port/${dptMatch[1]}` : undefined,
    action: 'ufw_block',
    rawLine: raw,
  };
}

export function parseKernelEventLine(line: string, nowMs = Date.now()): SecurityEvent | null {
  const raw = truncateRawLine(line);
  if (!raw) return null;
  const ufw = parseUfwBlockLine(raw, nowMs);
  if (ufw) return ufw;
  if (/out of memory|killed process|oom-kill/i.test(raw)) {
    const { timestamp, epochMs } = parseLogTimestamp(raw, nowMs);
    return {
      id: nextEventId('kern'),
      timestamp,
      epochMs,
      source: 'kernel',
      severity: 'critical',
      action: 'oom_kill',
      rawLine: raw,
    };
  }
  if (/segfault|EXT4-fs error|I\/O error|Buffer I\/O error|Call Trace:/i.test(raw)) {
    const { timestamp, epochMs } = parseLogTimestamp(raw, nowMs);
    return {
      id: nextEventId('kern'),
      timestamp,
      epochMs,
      source: 'kernel',
      severity: 'high',
      action: 'kernel_error',
      rawLine: raw,
    };
  }
  return null;
}

export function analyzeSecurityLogs(
  rawOutput: string,
  opts: { timeWindow: TimeWindowPreset; nowMs?: number },
): SecurityLogAnalysis {
  const nowMs = opts.nowMs ?? Date.now();
  const nonceMatch = rawOutput.match(/---NONCE:([a-zA-Z0-9_]+)---/);
  const nonce = nonceMatch?.[1] || '';

  const windowMs =
    opts.timeWindow === '1h' ? 3600_000 : opts.timeWindow === '7d' ? 7 * 86_400_000 : 86_400_000;
  const cutoffMs = nowMs - windowMs;

  const clientIpRaw = nonce ? extractSection(rawOutput, 'CLIENT_IP', nonce).trim() : '';
  const normClientIp = normalizeExtractedIp(clientIpRaw);
  const clientIp = isValidIpAddress(normClientIp) ? normClientIp : '';

  const authRaw = nonce ? extractSection(rawOutput, 'AUTH', nonce) : '';
  const nginxAccRaw = nonce ? extractSection(rawOutput, 'NGINX_ACCESS', nonce) : '';
  const nginxErrRaw = nonce ? extractSection(rawOutput, 'NGINX_ERROR', nonce) : '';
  const apacheAccRaw = nonce ? extractSection(rawOutput, 'APACHE_ACCESS', nonce) : '';
  const f2bLogRaw = nonce ? extractSection(rawOutput, 'FAIL2BAN_LOG', nonce) : '';
  const f2bStatusRaw = nonce ? extractSection(rawOutput, 'FAIL2BAN_STATUS', nonce) : '';
  const ufwStatusRaw = nonce ? extractSection(rawOutput, 'UFW_STATUS', nonce) : '';
  const kernelRaw = nonce ? extractSection(rawOutput, 'KERNEL', nonce) : '';

  const fail2banInstalled = f2bStatusRaw.includes('__F2B_INSTALLED__');
  const activeJails: string[] = [];
  const bannedByIp = new Map<string, Set<string>>();
  const ignoreIps = new Set<string>();
  const allBannedIps = new Set<string>();

  if (fail2banInstalled) {
    let currentJail = '';
    for (const line of f2bStatusRaw.split('\n')) {
      const t = line.trim();
      const jm = t.match(/^__JAIL:(.+)__$/);
      if (jm) {
        currentJail = jm[1]!.trim();
        if (currentJail && !activeJails.includes(currentJail)) activeJails.push(currentJail);
        continue;
      }
      if (t.includes('Banned IP list:') && currentJail) {
        const listPart = t.split('Banned IP list:')[1]?.trim() || '';
        for (const ip of listPart.split(/\s+/)) {
          if (isValidIpAddress(ip)) {
            allBannedIps.add(ip);
            if (!bannedByIp.has(ip)) bannedByIp.set(ip, new Set());
            bannedByIp.get(ip)!.add(currentJail);
          }
        }
      }
      if (t.startsWith('__IGNORE:')) {
        const igVal = t.slice(9).replace(/^\s*[-`|]+\s*/, '').trim();
        for (const token of igVal.split(/\s+/)) {
          if (isValidStrictCidrOrIp(token)) ignoreIps.add(token);
        }
      }
    }
  }

  const ufwActive = /Status:\s*active/i.test(ufwStatusRaw);
  const ufwDeniedIps: string[] = [];
  if (ufwActive) {
    for (const line of ufwStatusRaw.split('\n')) {
      const m = line.match(/\b(?:DENY|REJECT)(?:\s+IN)?\s+([0-9a-fA-F.:/]+)/i);
      if (m && isValidStrictCidrOrIp(m[1]!)) {
        ufwDeniedIps.push(m[1]!);
      }
    }
  }

  const withinWindow = (ev: SecurityEvent) => ev.epochMs === 0 || ev.epochMs >= cutoffMs;
  const events: SecurityEvent[] = [];

  for (const line of authRaw.split('\n')) {
    const ev = parseSshAuthLine(line, nowMs);
    if (ev && withinWindow(ev)) events.push(ev);
  }
  for (const line of nginxAccRaw.split('\n')) {
    const ev = parseWebAccessLine(line, nowMs);
    if (ev && withinWindow(ev)) events.push(ev);
  }
  for (const line of apacheAccRaw.split('\n')) {
    const ev = parseWebAccessLine(line, nowMs);
    if (ev && withinWindow(ev)) events.push(ev);
  }
  for (const line of nginxErrRaw.split('\n')) {
    const ev = parseWebErrorLine(line, nowMs);
    if (ev && withinWindow(ev)) events.push(ev);
  }
  for (const line of f2bLogRaw.split('\n')) {
    const ev = parseFail2banLogLine(line, nowMs);
    if (ev && withinWindow(ev)) events.push(ev);
  }
  for (const line of kernelRaw.split('\n')) {
    const ev = parseKernelEventLine(line, nowMs);
    if (ev && withinWindow(ev)) events.push(ev);
  }

  events.sort((a, b) => b.epochMs - a.epochMs);

  const ipMap = new Map<string, {
    sshFailed: number;
    sshAccepted: number;
    webProbes: number;
    web4xx5xx: number;
    ufwBlocks: number;
    totalEvents: number;
    users: Set<string>;
    paths: Map<string, number>;
    firstSeen: string;
    lastSeen: string;
    firstMs: number;
    lastMs: number;
  }>();

  const webPathMap = new Map<string, { count: number; statusCounts: Record<number, number>; ips: Set<string>; isKnownProbe: boolean }>();

  for (const ev of events) {
    if (ev.source === 'web_access' && ev.path) {
      const basePath = ev.path.split('?')[0] || ev.path;
      let wp = webPathMap.get(basePath);
      if (!wp) {
        wp = { count: 0, statusCounts: {}, ips: new Set(), isKnownProbe: isKnownProbePath(ev.path) };
        webPathMap.set(basePath, wp);
      }
      wp.count += 1;
      if (ev.statusCode) wp.statusCounts[ev.statusCode] = (wp.statusCounts[ev.statusCode] || 0) + 1;
      if (ev.ip) wp.ips.add(ev.ip);
    }

    if (!ev.ip) continue;
    let agg = ipMap.get(ev.ip);
    if (!agg) {
      agg = {
        sshFailed: 0,
        sshAccepted: 0,
        webProbes: 0,
        web4xx5xx: 0,
        ufwBlocks: 0,
        totalEvents: 0,
        users: new Set(),
        paths: new Map(),
        firstSeen: ev.timestamp,
        lastSeen: ev.timestamp,
        firstMs: ev.epochMs || nowMs,
        lastMs: ev.epochMs || 0,
      };
      ipMap.set(ev.ip, agg);
    }
    agg.totalEvents += 1;
    if (ev.action === 'ssh_failed' || ev.action === 'invalid_user') agg.sshFailed += 1;
    if (ev.action === 'ssh_accepted') agg.sshAccepted += 1;
    if (ev.action === 'web_probe') agg.webProbes += 1;
    if (ev.source === 'web_access' && ev.statusCode && ev.statusCode >= 400) agg.web4xx5xx += 1;
    if (ev.action === 'ufw_block') agg.ufwBlocks += 1;
    if (ev.username && ev.action !== 'ssh_accepted') agg.users.add(ev.username);
    if (ev.source === 'web_access' && ev.path) {
      const bp = ev.path.split('?')[0] || ev.path;
      agg.paths.set(bp, (agg.paths.get(bp) || 0) + 1);
    }
    if (ev.epochMs && ev.epochMs < agg.firstMs) {
      agg.firstMs = ev.epochMs;
      agg.firstSeen = ev.timestamp;
    }
    if (ev.epochMs && ev.epochMs > agg.lastMs) {
      agg.lastMs = ev.epochMs;
      agg.lastSeen = ev.timestamp;
    }
  }

  const topAttackers: AttackerIpSummary[] = [];
  for (const [ip, agg] of ipMap.entries()) {
    const scoreRaw =
      agg.sshFailed * 8 +
      agg.webProbes * 12 +
      Math.min(agg.web4xx5xx, 30) * 1 +
      Math.min(agg.ufwBlocks, 20) * 2;
    if (scoreRaw === 0 && agg.sshAccepted > 0) continue; // successful-only logins stay in Tab 3
    const threatScore = Math.min(100, Math.round(scoreRaw));
    const f2bWhitelisted = Array.from(ignoreIps).some((entry) => isIpInCidr(ip, entry));
    const ufwBlocked = ufwDeniedIps.some((entry) => isIpInCidr(ip, entry));
    const topPaths = Array.from(agg.paths.entries())
      .sort((a, b) => b[1] - a[1])
      .slice(0, 5)
      .map(([p]) => p);

    topAttackers.push({
      ip,
      isPrivate: isPrivateIp(ip),
      isLoopback: isLoopbackIp(ip),
      isCurrentClient: Boolean(clientIp && isIpInCidr(ip, clientIp)),
      totalEvents: agg.totalEvents,
      sshFailed: agg.sshFailed,
      sshAccepted: agg.sshAccepted,
      webProbes: agg.webProbes,
      web4xx5xx: agg.web4xx5xx,
      ufwBlocks: agg.ufwBlocks,
      triedUsers: Array.from(agg.users).slice(0, 8),
      topPaths,
      firstSeen: agg.firstSeen,
      lastSeen: agg.lastSeen,
      threatScore,
      f2bBannedJails: Array.from(bannedByIp.get(ip) || []),
      f2bWhitelisted,
      ufwBlocked,
    });
  }
  topAttackers.sort((a, b) => b.threatScore - a.threatScore || b.totalEvents - a.totalEvents);

  const topWebPaths: WebPathSummary[] = Array.from(webPathMap.entries())
    .map(([path, v]) => ({
      path,
      count: v.count,
      statusCounts: v.statusCounts,
      uniqueIps: v.ips.size,
      isKnownProbe: v.isKnownProbe,
    }))
    .sort((a, b) => (b.isKnownProbe ? 1 : 0) - (a.isKnownProbe ? 1 : 0) || b.count - a.count)
    .slice(0, 50);

  const successfulLogins = events.filter((e) => e.action === 'ssh_accepted');
  const criticalSystemEvents = events.filter((e) => e.source === 'kernel' && e.severity !== 'low');
  const sshFailedCount = events.filter((e) => e.action === 'ssh_failed' || e.action === 'invalid_user').length;
  const probeCount = events.filter((e) => e.action === 'web_probe').length;
  const webErrorCount = events.filter((e) => e.source === 'web_access' || e.source === 'web_error').length;
  const oomCount = events.filter((e) => e.action === 'oom_kill').length;
  const unblockedHighRiskIps = topAttackers.filter(
    (a) => a.threatScore >= 40 && a.f2bBannedJails.length === 0 && !a.ufwBlocked && !a.f2bWhitelisted && !a.isCurrentClient && !a.isLoopback,
  ).length;

  const suggestedF2bPresets: string[] = [];
  if (sshFailedCount >= 5 && !activeJails.includes('sshd')) suggestedF2bPresets.push('sshd');
  if (probeCount > 0 && !activeJails.includes('nginx-botsearch')) suggestedF2bPresets.push('nginx-botsearch');

  const warnings: string[] = [];
  if (!authRaw.trim()) warnings.push('Log SSH auth kosong atau butuh hak sudo.');
  if (!fail2banInstalled) warnings.push('Fail2ban belum terpasang; gunakan aksi Blokir UFW atau pasang Fail2ban.');
  if (!ufwActive) warnings.push('UFW tidak aktif atau belum terpasang.');

  return {
    clientIp,
    fail2banInstalled,
    ufwActive,
    activeJails,
    sourcesAvailable: {
      ssh_auth: Boolean(authRaw.trim()),
      web_access: Boolean(nginxAccRaw.trim() || apacheAccRaw.trim()),
      web_error: Boolean(nginxErrRaw.trim()),
      fail2ban: Boolean(f2bLogRaw.trim()),
      ufw: events.some((e) => e.source === 'ufw'),
      kernel: Boolean(kernelRaw.trim()),
    },
    events,
    topAttackers: topAttackers.slice(0, 100),
    successfulLogins,
    topWebPaths,
    criticalSystemEvents,
    totalBannedInFail2ban: allBannedIps.size,
    suggestedF2bPresets,
    summary: {
      totalEvents: events.length,
      sshFailedCount,
      sshAcceptedCount: successfulLogins.length,
      webErrorCount,
      probeCount,
      oomCount,
      unblockedHighRiskIps,
    },
    warnings,
  };
}

export function buildQuickBanFail2banCommand(jail: string, ip: string, useSudo = false): string {
  if (!isValidJailName(jail)) throw new Error('Nama jail Fail2ban tidak valid.');
  if (!isValidIpAddress(ip)) throw new Error('Alamat IP tidak valid.');
  const s = useSudo ? 'sudo -n ' : '';
  return `${s}fail2ban-client set ${shellQuote(jail)} banip ${shellQuote(ip.trim())} 2>&1`;
}

export function buildQuickUnbanFail2banCommand(jail: string, ip: string, useSudo = false): string {
  if (!isValidJailName(jail)) throw new Error('Nama jail Fail2ban tidak valid.');
  if (!isValidIpAddress(ip)) throw new Error('Alamat IP tidak valid.');
  const s = useSudo ? 'sudo -n ' : '';
  return `${s}fail2ban-client set ${shellQuote(jail)} unbanip ${shellQuote(ip.trim())} 2>&1`;
}

export function buildQuickUfwDenyCommand(ip: string, useSudo = false): string {
  if (!isValidIpAddress(ip)) throw new Error('Alamat IP tidak valid.');
  const s = useSudo ? 'sudo -n ' : '';
  return `${s}ufw insert 1 deny from ${shellQuote(ip.trim())} to any 2>&1`;
}

export function exportSecurityReportCsv(analysis: SecurityLogAnalysis): string {
  const esc = (val: unknown): string => {
    let s = String(val ?? '');
    if (/^[=+\-@\t\r]/.test(s)) s = `'${s}`;
    return `"${s.split('"').join('""')}"`;
  };
  const header = ['IP', 'Skor Ancaman', 'Privat', 'SSH Gagal', 'Web Probe', 'Web 4xx/5xx', 'UFW Block', 'User Dicoba', 'Banned Jail', 'UFW Deny', 'Whitelist', 'Terakhir Terlihat'];
  const rows = analysis.topAttackers.map((a) => [
    a.ip,
    a.threatScore,
    a.isPrivate ? 'Ya' : 'Tidak',
    a.sshFailed,
    a.webProbes,
    a.web4xx5xx,
    a.ufwBlocks,
    a.triedUsers.join('; '),
    a.f2bBannedJails.join('; '),
    a.ufwBlocked ? 'Ya' : 'Tidak',
    a.f2bWhitelisted ? 'Ya' : 'Tidak',
    a.lastSeen,
  ].map(esc).join(','));
  return [header.map(esc).join(','), ...rows].join('\n');
}

export function exportSecurityReportMarkdown(analysis: SecurityLogAnalysis, hostTitle: string): string {
  const lines = [
    `# Laporan Analisis Log Keamanan - ${hostTitle}`,
    '',
    `- **Total Event:** ${analysis.summary.totalEvents}`,
    `- **SSH Gagal / Invalid:** ${analysis.summary.sshFailedCount}`,
    `- **Login SSH Berhasil:** ${analysis.summary.sshAcceptedCount}`,
    `- **Web Probe / 4xx-5xx:** ${analysis.summary.probeCount} / ${analysis.summary.webErrorCount}`,
    `- **IP Aktif Diban Fail2ban:** ${analysis.totalBannedInFail2ban}`,
    `- **Event OOM Killer:** ${analysis.summary.oomCount}`,
    '',
    '## Top 15 IP Penyerang',
    '| IP | Skor | SSH Gagal | Probe | Status |',
    '| --- | --- | --- | --- | --- |',
  ];
  for (const a of analysis.topAttackers.slice(0, 15)) {
    const status = [
      a.f2bBannedJails.length ? `F2B(${a.f2bBannedJails.join(',')})` : '',
      a.ufwBlocked ? 'UFW' : '',
      a.f2bWhitelisted ? 'Whitelist' : '',
    ].filter(Boolean).join(' ') || 'Belum Diblokir';
    lines.push(`| ${a.ip} | ${a.threatScore} | ${a.sshFailed} | ${a.webProbes} | ${status} |`);
  }
  if (analysis.topWebPaths.length > 0) {
    lines.push('', '## Top 15 Path Web Error / Probe');
    for (const p of analysis.topWebPaths.slice(0, 15)) {
      lines.push(`- \`${redactQuerySecrets(p.path)}\` (${p.count}x, ${p.uniqueIps} IP)${p.isKnownProbe ? ' [PROBE]' : ''}`);
    }
  }
  return sanitizeLogsForAi(lines.join('\n'));
}

export function buildAiSecurityAnalysisPrompt(analysis: SecurityLogAnalysis, hostTitle: string): string {
  const md = exportSecurityReportMarkdown(analysis, hostTitle);
  const kernLines = analysis.criticalSystemEvents
    .slice(0, 10)
    .map((e) => `- [${e.action}] ${e.rawLine}`)
    .join('\n');
  return sanitizeLogsForAi(
    `Analisa insiden keamanan dari server ${hostTitle} berikut. Berikan ringkasan risiko utama, IP/path yang perlu segera ditindak, dan rekomendasi hardening konkret:\n\n${md}` +
      (kernLines ? `\n\n## Event Sistem Kritis\n${kernLines}` : ''),
  );
}
