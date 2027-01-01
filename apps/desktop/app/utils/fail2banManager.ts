import { shellQuote, isValidCidrOrIp, isValidHostOrIp } from './shellSafe.ts';
import { buildSudoParts } from './wireguardManager.ts';
import { FAIL2BAN_JAIL_PRESETS } from './fail2banPresets.ts';

// ==================== TYPES ====================

export type Fail2banServiceAction = 'start' | 'stop' | 'restart' | 'reload' | 'enable' | 'test';
export type Fail2banBackend = 'auto' | 'systemd' | 'pyinotify' | 'polling' | 'gamin';

export interface Fail2banDefaultConfig {
  bantime: string;
  findtime: string;
  maxretry: number;
  ignoreip: string;
  backend: Fail2banBackend;
  banaction: string;
  banactionAllports?: string;
  bantimeIncrement: boolean;
  bantimeFactor: string;
  bantimeMaxtime: string;
  destemail?: string;
  sender?: string;
  action?: string;
}

export interface Fail2banJailConfig {
  name: string;
  enabled: boolean;
  port?: string;
  protocol?: string;
  filter?: string;
  logpath?: string;
  backend?: string;
  maxretry?: number;
  findtime?: string;
  bantime?: string;
  action?: string;
  ignoreip?: string;
  sourceFile?: string;
  isManagedByBoba?: boolean;
  rawOptions?: Record<string, string>;
}

export interface Fail2banRuntimeJail {
  name: string;
  currentlyFailed: number;
  totalFailed: number;
  currentlyBanned: number;
  totalBanned: number;
  bannedIps: string[];
  fileList: string[];
}

export interface Fail2banFilterSummary {
  name: string;
  hasConf: boolean;
  hasLocal: boolean;
}

export interface Fail2banBackupItem {
  filename: string;
  size: string;
  createdAt: string;
}

export interface Fail2banStatus {
  isInstalled: boolean;
  version: string;
  isActive: boolean;
  serviceState: 'active' | 'inactive' | 'failed' | 'unknown';
  configAccessDenied: boolean;
  clientIp: string;
  detectedLogBackend: 'systemd' | 'auto';
  availableBanActions: string[];
  runtimeJails: Fail2banRuntimeJail[];
  configuredJails: Fail2banJailConfig[];
  defaultConfig: Fail2banDefaultConfig;
  filters: Fail2banFilterSummary[];
  existingLogPaths: string[];
  configFiles: string[];
  errorMessage?: string;
}

export interface Fail2banRegexTestResult {
  matched: number;
  missed: number;
  ignored: number;
  totalLines: number;
  sampleMatches: string[];
  rawOutput: string;
  ok: boolean;
}

export const FAIL2BAN_BACKUP_DIR = '/var/backups/boba-fail2ban';

export const DEFAULT_FAIL2BAN_CONFIG: Fail2banDefaultConfig = {
  bantime: '1h',
  findtime: '10m',
  maxretry: 5,
  ignoreip: '127.0.0.1/8 ::1',
  backend: 'auto',
  banaction: 'iptables-multiport',
  banactionAllports: 'iptables-allports',
  bantimeIncrement: false,
  bantimeFactor: '1',
  bantimeMaxtime: '5w',
  destemail: '',
  sender: '',
  action: '',
};

export const DURATION_QUICK_OPTIONS = [
  { label: '5 menit', value: '5m' },
  { label: '10 menit', value: '10m' },
  { label: '30 menit', value: '30m' },
  { label: '1 jam', value: '1h' },
  { label: '6 jam', value: '6h' },
  { label: '1 hari', value: '1d' },
  { label: '1 minggu', value: '1w' },
  { label: 'Permanen (-1)', value: '-1' },
];

export const BANACTION_OPTIONS = [
  { value: 'ufw', label: 'ufw (Direkomendasikan jika UFW aktif)' },
  { value: 'iptables-multiport', label: 'iptables-multiport (Standar klasik)' },
  { value: 'iptables-nft', label: 'iptables-nft (Ubuntu 22+/Debian 12+)' },
  { value: 'nftables-multiport', label: 'nftables-multiport (Modern nftables)' },
  { value: 'firewallcmd-rich-rules', label: 'firewallcmd-rich-rules (RHEL/CentOS/Alma)' },
  { value: 'firewallcmd-ipset', label: 'firewallcmd-ipset (RHEL dengan ipset)' },
];

// ==================== BASE64 (UTF-8 SAFE) ====================

export function toBase64Utf8(input: string): string {
  const bytes = new TextEncoder().encode(input);
  let binary = '';
  for (let i = 0; i < bytes.length; i++) {
    binary += String.fromCharCode(bytes[i]!);
  }
  return btoa(binary);
}

// ==================== VALIDATORS ====================

export function isValidJailName(name: string): boolean {
  const v = (name ?? '').trim();
  if (!v || v.toUpperCase() === 'DEFAULT' || v.toUpperCase() === 'INCLUDES') return false;
  return /^[a-zA-Z0-9][a-zA-Z0-9_-]{0,63}$/.test(v);
}

export function isValidFilterName(name: string): boolean {
  const v = (name ?? '').trim();
  if (!v || v.includes('..') || v.includes('/') || v.includes('\\')) return false;
  if (v.startsWith('.') || v.startsWith('-')) return false;
  return /^[a-zA-Z0-9][a-zA-Z0-9_.-]{0,63}$/.test(v);
}

export function isValidDuration(value: string): boolean {
  const v = (value ?? '').trim();
  if (!v) return false;
  if (v === '-1') return true;
  // Fail2ban supports integers (seconds) or units: s, m, h, d, w, y (also combined e.g. 1h30m)
  return /^(\d+[smhdwy]?)+$/i.test(v) && !/^0+[smhdwy]?$/i.test(v);
}

export function isValidPortSpec(value: string): boolean {
  const v = (value ?? '').trim();
  if (!v || v.startsWith('-')) return false;
  if (/[\s'"`;|&<>(){}$\\!\r\n]/.test(v)) return false;
  return /^[a-zA-Z0-9,:-]+$/.test(v);
}

export function isValidLogPath(value: string): boolean {
  const v = (value ?? '').trim();
  if (!v) return false;
  if (/['"`;|&<>(){}$\\!\r\n]/.test(v)) return false;
  const parts = v.split(/\s+/).filter(Boolean);
  return parts.length > 0 && parts.every((p) => p.startsWith('/') && !p.includes('..'));
}

export function isValidIgnoreIpEntry(entry: string): boolean {
  const v = (entry ?? '').trim();
  if (!v) return false;
  if (v.toLowerCase() === 'localhost') return true;
  return isValidCidrOrIp(v) || isValidHostOrIp(v);
}

export function validateIgnoreIpList(list: string): { valid: boolean; invalidEntries: string[] } {
  const tokens = (list ?? '').split(/[\s,]+/).map((s) => s.trim()).filter(Boolean);
  const invalidEntries = tokens.filter((t) => !isValidIgnoreIpEntry(t));
  return { valid: invalidEntries.length === 0, invalidEntries };
}

export function isValidBackend(value: string): value is Fail2banBackend {
  return ['auto', 'systemd', 'pyinotify', 'polling', 'gamin'].includes(value.trim());
}

export function isValidBanAction(value: string): boolean {
  const v = (value ?? '').trim();
  if (!v || v.startsWith('-')) return false;
  return /^[a-zA-Z0-9][a-zA-Z0-9._-]{0,63}$/.test(v);
}

export function isValidConfigFilePath(path: string): boolean {
  const v = (path ?? '').trim();
  if (!v || v.includes('..') || v.includes('\\') || /[\s'"`;|&<>(){}$!\r\n]/.test(v)) return false;
  if (v === '/etc/fail2ban/jail.local') return true;
  if (/^\/etc\/fail2ban\/jail\.d\/[a-zA-Z0-9][a-zA-Z0-9_.-]{0,80}\.(conf|local)$/.test(v)) return true;
  return false;
}

export function isValidBackupFilename(filename: string): boolean {
  const v = (filename ?? '').trim();
  if (!v || v.includes('/') || v.includes('\\') || v.includes('..')) return false;
  return /^fail2ban-backup-[a-zA-Z0-9_.-]+\.tar\.gz$/.test(v);
}

export function isSafeBackupArchiveEntry(entry: string): boolean {
  const clean = entry.trim().replace(/^\.\//, '');
  if (!clean) return true;
  if (clean.startsWith('/') || clean.includes('..') || clean.includes('\\')) return false;
  return /^fail2ban(\/|$)/.test(clean);
}

export function isIpCoveredByIgnoreList(ip: string, ignoreList: string): boolean {
  const target = (ip ?? '').trim();
  if (!target) return true;
  const tokens = (ignoreList ?? '').split(/[\s,]+/).map((s) => s.trim()).filter(Boolean);
  return tokens.some((token) => {
    if (token === target) return true;
    const [net, prefixStr] = token.split('/');
    if (!net || prefixStr === undefined) return false;
    if (/^(\d{1,3}\.){3}\d{1,3}$/.test(target) && /^(\d{1,3}\.){3}\d{1,3}$/.test(net)) {
      const prefix = Number(prefixStr);
      if (Number.isNaN(prefix) || prefix < 0 || prefix > 32) return false;
      const toInt = (s: string) =>
        s.split('.').reduce((acc, o) => ((acc << 8) + Number(o)) >>> 0, 0);
      const mask = prefix === 0 ? 0 : (0xffffffff << (32 - prefix)) >>> 0;
      return (toInt(target) & mask) === (toInt(net) & mask);
    }
    return false;
  });
}

// ==================== INI PARSING & SERIALIZING ====================

export function parseIniSections(content: string): Record<string, Record<string, string>> {
  const result: Record<string, Record<string, string>> = {};
  let currentSection = '';
  let lastKey = '';

  const lines = (content ?? '').replace(/\r\n/g, '\n').split('\n');
  for (const rawLine of lines) {
    const trimmed = rawLine.trim();
    if (!trimmed || trimmed.startsWith('#') || trimmed.startsWith(';')) continue;

    // Continuation line (starts with space/tab and we have an active key)
    if ((rawLine.startsWith(' ') || rawLine.startsWith('\t')) && currentSection && lastKey) {
      result[currentSection]![lastKey] = `${result[currentSection]![lastKey]}\n${trimmed}`;
      continue;
    }

    const secMatch = trimmed.match(/^\[([^\]]+)\]$/);
    if (secMatch) {
      currentSection = secMatch[1]!.trim();
      if (!result[currentSection]) result[currentSection] = {};
      lastKey = '';
      continue;
    }

    if (!currentSection) continue;
    const eqIdx = trimmed.indexOf('=');
    if (eqIdx === -1) continue;
    const key = trimmed.slice(0, eqIdx).trim();
    const val = trimmed.slice(eqIdx + 1).trim();
    result[currentSection]![key] = val;
    lastKey = key;
  }

  return result;
}

export function extractDefaultConfigFromIni(sections: Record<string, Record<string, string>>): Fail2banDefaultConfig {
  const def = sections['DEFAULT'] || {};
  const maxretryRaw = parseInt(def['maxretry'] ?? '', 10);
  const backendRaw = (def['backend'] ?? 'auto').trim();
  const incRaw = (def['bantime.increment'] ?? '').trim().toLowerCase();

  return {
    bantime: def['bantime'] || DEFAULT_FAIL2BAN_CONFIG.bantime,
    findtime: def['findtime'] || DEFAULT_FAIL2BAN_CONFIG.findtime,
    maxretry: !Number.isNaN(maxretryRaw) && maxretryRaw > 0 ? maxretryRaw : DEFAULT_FAIL2BAN_CONFIG.maxretry,
    ignoreip: def['ignoreip'] || DEFAULT_FAIL2BAN_CONFIG.ignoreip,
    backend: isValidBackend(backendRaw) ? backendRaw : 'auto',
    banaction: def['banaction'] || DEFAULT_FAIL2BAN_CONFIG.banaction,
    banactionAllports: def['banaction_allports'] || DEFAULT_FAIL2BAN_CONFIG.banactionAllports,
    bantimeIncrement: incRaw === 'true' || incRaw === 'yes' || incRaw === '1',
    bantimeFactor: def['bantime.factor'] || DEFAULT_FAIL2BAN_CONFIG.bantimeFactor,
    bantimeMaxtime: def['bantime.maxtime'] || DEFAULT_FAIL2BAN_CONFIG.bantimeMaxtime,
    destemail: def['destemail'] || '',
    sender: def['sender'] || '',
    action: def['action'] || '',
  };
}

/**
 * Update ONLY the [DEFAULT] section in jail.local while keeping any manual [jail] sections intact.
 */
export function serializeDefaultConfigToJailLocal(
  config: Fail2banDefaultConfig,
  existingContent = '',
): string {
  const lines: string[] = [
    '# Dikelola oleh BOBA Fail2ban Manager',
    '[DEFAULT]',
    `ignoreip = ${config.ignoreip.trim() || '127.0.0.1/8 ::1'}`,
    `bantime = ${config.bantime.trim()}`,
    `findtime = ${config.findtime.trim()}`,
    `maxretry = ${Math.max(1, Math.floor(config.maxretry))}`,
    `backend = ${config.backend}`,
    `banaction = ${config.banaction.trim()}`,
  ];
  if (config.banactionAllports && config.banactionAllports.trim()) {
    lines.push(`banaction_allports = ${config.banactionAllports.trim()}`);
  }
  if (config.bantimeIncrement) {
    lines.push('bantime.increment = true');
    if (config.bantimeFactor && config.bantimeFactor.trim()) {
      lines.push(`bantime.factor = ${config.bantimeFactor.trim()}`);
    }
    if (config.bantimeMaxtime && config.bantimeMaxtime.trim()) {
      lines.push(`bantime.maxtime = ${config.bantimeMaxtime.trim()}`);
    }
  }
  if (config.destemail && config.destemail.trim()) {
    lines.push(`destemail = ${config.destemail.trim()}`);
  }
  if (config.sender && config.sender.trim()) {
    lines.push(`sender = ${config.sender.trim()}`);
  }
  if (config.action && config.action.trim()) {
    lines.push(`action = ${config.action.trim()}`);
  }

  // Preserve non-DEFAULT sections from existing jail.local
  const existingLines = (existingContent ?? '').replace(/\r\n/g, '\n').split('\n');
  const preservedLines: string[] = [];
  let inDefault = false;
  let sawOtherSection = false;
  let sawDefault = false;

  for (const line of existingLines) {
    const trimmed = line.trim();
    const secMatch = trimmed.match(/^\[([^\]]+)\]$/);
    if (secMatch) {
      const secName = secMatch[1]!.trim();
      if (secName === 'DEFAULT') {
        inDefault = true;
        sawDefault = true;
        continue;
      } else {
        inDefault = false;
        sawOtherSection = true;
        preservedLines.push(line);
        continue;
      }
    }
    if (inDefault) continue;
    // Keep lines belonging to other sections, or preamble comments if there was no [DEFAULT]
    if (sawOtherSection || (!sawDefault && trimmed && !trimmed.startsWith('# Dikelola oleh BOBA'))) {
      if (sawOtherSection) preservedLines.push(line);
    }
  }

  const tail = preservedLines.join('\n').trim();
  return tail ? `${lines.join('\n')}\n\n${tail}\n` : `${lines.join('\n')}\n`;
}

export function serializeJailDropIn(jail: Fail2banJailConfig): string {
  const lines: string[] = [
    '# Dikelola oleh BOBA Fail2ban Manager',
    `[${jail.name.trim()}]`,
    `enabled = ${jail.enabled ? 'true' : 'false'}`,
  ];
  if (jail.port && jail.port.trim()) lines.push(`port = ${jail.port.trim()}`);
  if (jail.protocol && jail.protocol.trim()) lines.push(`protocol = ${jail.protocol.trim()}`);
  if (jail.filter && jail.filter.trim()) lines.push(`filter = ${jail.filter.trim()}`);
  if (jail.backend && jail.backend.trim()) lines.push(`backend = ${jail.backend.trim()}`);
  if (jail.logpath && jail.logpath.trim()) lines.push(`logpath = ${jail.logpath.trim()}`);
  if (jail.maxretry !== undefined && jail.maxretry > 0) lines.push(`maxretry = ${Math.floor(jail.maxretry)}`);
  if (jail.findtime && jail.findtime.trim()) lines.push(`findtime = ${jail.findtime.trim()}`);
  if (jail.bantime && jail.bantime.trim()) lines.push(`bantime = ${jail.bantime.trim()}`);
  if (jail.ignoreip && jail.ignoreip.trim()) lines.push(`ignoreip = ${jail.ignoreip.trim()}`);
  if (jail.action && jail.action.trim()) lines.push(`action = ${jail.action.trim()}`);
  return `${lines.join('\n')}\n`;
}

// ==================== STATUS CHECK & PARSER ====================

export function buildFail2banStatusCommand(useSudo = false, sudoPass?: string): string {
  const { auth, sudo } = buildSudoParts(useSudo, sudoPass);
  const candidateLogs = Array.from(
    new Set(FAIL2BAN_JAIL_PRESETS.flatMap((p) => p.logpathCandidates))
  );
  const logChecks = candidateLogs
    .map((p) => (p.includes('*') ? `ls ${p} >/dev/null 2>&1 && echo ${shellQuote(p)}` : `[ -e ${shellQuote(p)} ] && echo ${shellQuote(p)}`))
    .join(' ; ');

  const scriptParts: string[] = [];
  if (auth) scriptParts.push(auth);

  scriptParts.push(
    `printf 'CLIENT_IP=%s\\n' "\${SSH_CLIENT%% *}"`,
    `if ! command -v fail2ban-client >/dev/null 2>&1; then echo "INSTALLED=0"; exit 0; fi`,
    `echo "INSTALLED=1"`,
    `printf 'VERSION=' ; fail2ban-client -V 2>&1 | head -n 1 || true`,
    `SVC_STATE="unknown"`,
    `if command -v systemctl >/dev/null 2>&1; then SVC_STATE=$(systemctl is-active fail2ban 2>/dev/null || echo "inactive"); elif command -v rc-service >/dev/null 2>&1; then if rc-service fail2ban status >/dev/null 2>&1; then SVC_STATE="active"; else SVC_STATE="inactive"; fi; fi`,
    `printf 'SERVICE_STATE=%s\\n' "$SVC_STATE"`,
    `if command -v journalctl >/dev/null 2>&1 && [ -d /run/systemd/system ]; then echo "LOG_BACKEND=systemd"; else echo "LOG_BACKEND=auto"; fi`,
    `printf 'BAN_ACTIONS=' ; for act in ufw iptables-nft iptables-multiport nftables-multiport firewallcmd-rich-rules firewallcmd-ipset; do if [ -f "/etc/fail2ban/action.d/\${act}.conf" ]; then printf '%s ' "$act"; fi; done ; echo ''`,
    `if [ ! -r /etc/fail2ban/jail.conf ] && [ ! -r /etc/fail2ban/jail.local ] && [ "${useSudo ? '1' : '0'}" = "0" ]; then echo "ACCESS_DENIED=1"; fi`,
    `echo "===RUNTIME_START==="`,
    `STATUS_OUT=$(${sudo}fail2ban-client status 2>&1) || true`,
    `echo "$STATUS_OUT"`,
    `if echo "$STATUS_OUT" | grep -qiE "permission denied|are you root"; then echo "ACCESS_DENIED=1"; fi`,
    `JAIL_LIST=$(echo "$STATUS_OUT" | awk -F':' '/Jail list:/ {print $2}' | tr ',' ' ')`,
    `for j in $JAIL_LIST; do echo "===JAIL_RUNTIME:$j==="; ${sudo}fail2ban-client status "$j" 2>&1 || true; done`,
    `echo "===RUNTIME_END==="`,
    `echo "===CONFIG_FILES==="`,
    `[ -f /etc/fail2ban/jail.local ] && echo "/etc/fail2ban/jail.local"`,
    `for f in /etc/fail2ban/jail.d/*.conf /etc/fail2ban/jail.d/*.local; do [ -f "$f" ] && echo "$f"; done`,
    `echo "===CONFIG_CONTENTS==="`,
    `if [ -f /etc/fail2ban/jail.local ]; then echo "---FILE:/etc/fail2ban/jail.local---"; ${sudo}cat /etc/fail2ban/jail.local 2>/dev/null || true; fi`,
    `for f in /etc/fail2ban/jail.d/*.conf /etc/fail2ban/jail.d/*.local; do if [ -f "$f" ]; then echo "---FILE:$f---"; ${sudo}cat "$f" 2>/dev/null || true; fi; done`,
    `echo "===CONFIG_END==="`,
    `echo "===FILTERS_START==="`,
    `for f in /etc/fail2ban/filter.d/*.conf /etc/fail2ban/filter.d/*.local; do [ -f "$f" ] && basename "$f"; done`,
    `echo "===FILTERS_END==="`,
    `echo "===EXISTING_LOGS==="`,
    `{ ${logChecks} ; } 2>/dev/null || true`,
    `echo "===LOGS_END==="`,
  );

  return scriptParts.join(' ; ');
}

export function parseFail2banStatus(rawOutput: string): Fail2banStatus {
  const text = (rawOutput ?? '').replace(/\r\n/g, '\n');
  const lines = text.split('\n');

  const base: Fail2banStatus = {
    isInstalled: false,
    version: '',
    isActive: false,
    serviceState: 'unknown',
    configAccessDenied: false,
    clientIp: '',
    detectedLogBackend: 'auto',
    availableBanActions: [],
    runtimeJails: [],
    configuredJails: [],
    defaultConfig: { ...DEFAULT_FAIL2BAN_CONFIG },
    filters: [],
    existingLogPaths: [],
    configFiles: [],
  };

  const clientIpMatch = text.match(/^CLIENT_IP=(.*)$/m);
  if (clientIpMatch) base.clientIp = clientIpMatch[1]!.trim();

  if (/^INSTALLED=0$/m.test(text) && !/^INSTALLED=1$/m.test(text)) {
    return base;
  }
  if (/^INSTALLED=1$/m.test(text)) {
    base.isInstalled = true;
  }

  const verMatch = text.match(/^VERSION=(.+)$/m);
  if (verMatch) base.version = verMatch[1]!.trim();

  const stateMatch = text.match(/^SERVICE_STATE=(.+)$/m);
  if (stateMatch) {
    const s = stateMatch[1]!.trim().toLowerCase();
    if (s === 'active') base.serviceState = 'active';
    else if (s === 'failed') base.serviceState = 'failed';
    else if (s === 'inactive') base.serviceState = 'inactive';
    else base.serviceState = 'unknown';
    base.isActive = s === 'active';
  }

  if (/^LOG_BACKEND=systemd$/m.test(text)) base.detectedLogBackend = 'systemd';

  const actMatch = text.match(/^BAN_ACTIONS=(.*)$/m);
  if (actMatch) {
    base.availableBanActions = actMatch[1]!.split(/\s+/).map((s) => s.trim()).filter(Boolean);
  }

  if (/^ACCESS_DENIED=1$/m.test(text)) base.configAccessDenied = true;

  // Parse Runtime Jails
  const rtStart = lines.indexOf('===RUNTIME_START===');
  const rtEnd = lines.indexOf('===RUNTIME_END===');
  if (rtStart !== -1 && rtEnd > rtStart) {
    let curJail: Fail2banRuntimeJail | null = null;
    for (let i = rtStart + 1; i < rtEnd; i++) {
      const l = lines[i]!;
      const jailHeader = l.match(/^===JAIL_RUNTIME:(.+)===$/);
      if (jailHeader) {
        if (curJail) base.runtimeJails.push(curJail);
        curJail = {
          name: jailHeader[1]!.trim(),
          currentlyFailed: 0,
          totalFailed: 0,
          currentlyBanned: 0,
          totalBanned: 0,
          bannedIps: [],
          fileList: [],
        };
        continue;
      }
      if (!curJail) continue;
      const cf = l.match(/Currently failed:\s*(\d+)/i);
      if (cf) curJail.currentlyFailed = parseInt(cf[1]!, 10);
      const tf = l.match(/Total failed:\s*(\d+)/i);
      if (tf) curJail.totalFailed = parseInt(tf[1]!, 10);
      const cb = l.match(/Currently banned:\s*(\d+)/i);
      if (cb) curJail.currentlyBanned = parseInt(cb[1]!, 10);
      const tb = l.match(/Total banned:\s*(\d+)/i);
      if (tb) curJail.totalBanned = parseInt(tb[1]!, 10);
      const fl = l.match(/File list:\s*(.+)/i);
      if (fl) curJail.fileList = fl[1]!.trim().split(/\s+/).filter(Boolean);
      const bl = l.match(/Banned IP list:\s*(.*)/i);
      if (bl) curJail.bannedIps = bl[1]!.trim().split(/\s+/).filter(Boolean);
    }
    if (curJail) base.runtimeJails.push(curJail);
  }

  // Parse Config File list
  const cfStart = lines.indexOf('===CONFIG_FILES===');
  const ccStart = lines.indexOf('===CONFIG_CONTENTS===');
  if (cfStart !== -1 && ccStart > cfStart) {
    base.configFiles = lines.slice(cfStart + 1, ccStart).map((s) => s.trim()).filter(Boolean);
  }

  // Parse Config Contents in Fail2ban load order: jail.d/*.conf -> jail.local -> jail.d/*.local
  const ccEnd = lines.indexOf('===CONFIG_END===');
  if (ccStart !== -1 && ccEnd > ccStart) {
    const fileContents: Array<{ path: string; content: string }> = [];
    let currentPath = '';
    let buffer: string[] = [];
    for (let i = ccStart + 1; i < ccEnd; i++) {
      const l = lines[i]!;
      const fm = l.match(/^---FILE:(.+)---$/);
      if (fm) {
        if (currentPath) fileContents.push({ path: currentPath, content: buffer.join('\n') });
        currentPath = fm[1]!.trim();
        buffer = [];
      } else {
        buffer.push(l);
      }
    }
    if (currentPath) fileContents.push({ path: currentPath, content: buffer.join('\n') });

    const sortRank = (p: string) => {
      if (p.startsWith('/etc/fail2ban/jail.d/') && p.endsWith('.conf')) return 1;
      if (p === '/etc/fail2ban/jail.local') return 2;
      if (p.startsWith('/etc/fail2ban/jail.d/') && p.endsWith('.local')) return 3;
      return 4;
    };
    fileContents.sort((a, b) => sortRank(a.path) - sortRank(b.path) || a.path.localeCompare(b.path));

    const mergedDefault: Record<string, string> = {};
    const jailMap = new Map<string, Fail2banJailConfig>();

    for (const fc of fileContents) {
      const secs = parseIniSections(fc.content);
      if (secs['DEFAULT']) {
        Object.assign(mergedDefault, secs['DEFAULT']);
      }
      for (const [secName, kv] of Object.entries(secs)) {
        if (secName === 'DEFAULT' || secName === 'INCLUDES') continue;
        const prev = jailMap.get(secName);
        const mergedKv = { ...(prev?.rawOptions || {}), ...kv };
        const enabledVal = (mergedKv['enabled'] ?? '').trim().toLowerCase();
        const maxretryNum = mergedKv['maxretry'] ? parseInt(mergedKv['maxretry'], 10) : undefined;
        jailMap.set(secName, {
          name: secName,
          enabled: enabledVal === 'true' || enabledVal === 'yes' || enabledVal === '1',
          port: mergedKv['port'],
          protocol: mergedKv['protocol'],
          filter: mergedKv['filter'] || secName,
          logpath: mergedKv['logpath'],
          backend: mergedKv['backend'],
          maxretry: maxretryNum && !Number.isNaN(maxretryNum) ? maxretryNum : undefined,
          findtime: mergedKv['findtime'],
          bantime: mergedKv['bantime'],
          action: mergedKv['action'],
          ignoreip: mergedKv['ignoreip'],
          sourceFile: fc.path,
          isManagedByBoba: fc.path.startsWith('/etc/fail2ban/jail.d/99-boba-'),
          rawOptions: mergedKv,
        });
      }
    }

    base.defaultConfig = extractDefaultConfigFromIni({ DEFAULT: mergedDefault });
    base.configuredJails = Array.from(jailMap.values()).sort((a, b) => a.name.localeCompare(b.name));
  }

  // Parse Filters
  const flStart = lines.indexOf('===FILTERS_START===');
  const flEnd = lines.indexOf('===FILTERS_END===');
  if (flStart !== -1 && flEnd > flStart) {
    const fMap = new Map<string, Fail2banFilterSummary>();
    for (let i = flStart + 1; i < flEnd; i++) {
      const f = lines[i]!.trim();
      if (!f || f.includes('*')) continue;
      if (f.endsWith('.conf')) {
        const name = f.slice(0, -5);
        const cur = fMap.get(name) || { name, hasConf: false, hasLocal: false };
        cur.hasConf = true;
        fMap.set(name, cur);
      } else if (f.endsWith('.local')) {
        const name = f.slice(0, -6);
        const cur = fMap.get(name) || { name, hasConf: false, hasLocal: false };
        cur.hasLocal = true;
        fMap.set(name, cur);
      }
    }
    base.filters = Array.from(fMap.values()).sort((a, b) => a.name.localeCompare(b.name));
  }

  // Parse Existing Logs
  const elStart = lines.indexOf('===EXISTING_LOGS===');
  const elEnd = lines.indexOf('===LOGS_END===');
  if (elStart !== -1 && elEnd > elStart) {
    base.existingLogPaths = Array.from(
      new Set(lines.slice(elStart + 1, elEnd).map((s) => s.trim()).filter(Boolean))
    );
  }

  return base;
}

// ==================== SAFE WRITE + ROLLBACK ====================

export function buildSafeWriteConfigCommand(
  targetPath: string,
  content: string,
  useSudo = false,
  sudoPass?: string,
  options?: { reload?: boolean },
): string {
  const { auth, sudo } = buildSudoParts(useSudo, sudoPass);
  const b64 = toBase64Utf8(content);
  const bakPath = `${targetPath}.boba-bak`;
  const tmpPath = `${targetPath}.boba-tmp`;
  const reload = options?.reload !== false;
  const qTarget = shellQuote(targetPath);
  const qBak = shellQuote(bakPath);
  const qTmp = shellQuote(tmpPath);
  const qDir = shellQuote(targetPath.slice(0, targetPath.lastIndexOf('/')));

  const parts: string[] = [];
  if (auth) parts.push(auth);
  parts.push(
    `${sudo}mkdir -p ${qDir}`,
    `HAD_OLD=0 ; if ${sudo}test -f ${qTarget}; then HAD_OLD=1 ; ${sudo}cp -a ${qTarget} ${qBak} ; fi`,
    `printf '%s' ${shellQuote(b64)} | base64 -d | ${sudo}tee ${qTmp} >/dev/null`,
    `${sudo}chmod 644 ${qTmp}`,
    `${sudo}mv ${qTmp} ${qTarget}`,
    `if ! TEST_OUT=$(${sudo}fail2ban-client -t 2>&1); then echo "CONFIG_TEST_FAILED"; echo "$TEST_OUT"; if [ "$HAD_OLD" = "1" ]; then ${sudo}mv ${qBak} ${qTarget}; else ${sudo}rm -f ${qTarget}; fi; exit 1; fi`,
    `${sudo}rm -f ${qBak}`,
  );
  if (reload) {
    parts.push(`${sudo}fail2ban-client reload 2>&1 || ${sudo}systemctl reload fail2ban 2>&1 || true`);
  }
  parts.push('echo "CONFIG_SAVED_OK"');
  return parts.join(' ; ');
}

// ==================== SERVICE & INSTALL COMMANDS ====================

export function buildInstallFail2banScript(useSudo = false, sudoPass?: string): string {
  const { auth, sudo } = buildSudoParts(useSudo, sudoPass);
  const parts: string[] = [];
  if (auth) parts.push(auth);
  parts.push(
    `if command -v apt-get >/dev/null 2>&1; then ${sudo}apt-get update -y && ${sudo}DEBIAN_FRONTEND=noninteractive apt-get install -y fail2ban; ` +
    `elif command -v dnf >/dev/null 2>&1; then ${sudo}dnf install -y epel-release 2>/dev/null || true ; ${sudo}dnf install -y fail2ban; ` +
    `elif command -v yum >/dev/null 2>&1; then ${sudo}yum install -y epel-release 2>/dev/null || true ; ${sudo}yum install -y fail2ban; ` +
    `elif command -v apk >/dev/null 2>&1; then ${sudo}apk add --no-cache fail2ban; ` +
    `elif command -v pacman >/dev/null 2>&1; then ${sudo}pacman -Sy --noconfirm fail2ban; ` +
    `else echo "Package manager tidak didukung"; exit 1; fi`,
    `if command -v systemctl >/dev/null 2>&1; then ${sudo}systemctl enable --now fail2ban; ` +
    `elif command -v rc-update >/dev/null 2>&1; then ${sudo}rc-update add fail2ban default 2>/dev/null || true ; ${sudo}rc-service fail2ban start; fi`,
    `echo "FAIL2BAN_INSTALLED_OK"`,
  );
  return parts.join(' ; ');
}

export function buildFail2banServiceCommand(
  action: Fail2banServiceAction,
  useSudo = false,
  sudoPass?: string,
): string {
  const { auth, sudo } = buildSudoParts(useSudo, sudoPass);
  const prefix = auth ? `${auth} ; ` : '';
  if (action === 'test') {
    return `${prefix}${sudo}fail2ban-client -t 2>&1`;
  }
  if (action === 'reload') {
    return `${prefix}${sudo}fail2ban-client reload 2>&1 || ${sudo}systemctl reload fail2ban 2>&1`;
  }
  if (action === 'enable') {
    return `${prefix}if command -v systemctl >/dev/null 2>&1; then ${sudo}systemctl enable --now fail2ban 2>&1; else ${sudo}rc-update add fail2ban default 2>&1 && ${sudo}rc-service fail2ban start 2>&1; fi`;
  }
  return `${prefix}if command -v systemctl >/dev/null 2>&1; then ${sudo}systemctl ${action} fail2ban 2>&1; else ${sudo}rc-service fail2ban ${action} 2>&1; fi`;
}

// ==================== IP BAN / UNBAN ====================

export function buildBanIpCommand(jail: string, ip: string, useSudo = false, sudoPass?: string): string {
  if (!isValidJailName(jail)) throw new Error('Nama jail tidak valid.');
  if (!isValidCidrOrIp(ip)) throw new Error('Alamat IP tidak valid.');
  const { auth, sudo } = buildSudoParts(useSudo, sudoPass);
  return `${auth ? `${auth} ; ` : ''}${sudo}fail2ban-client set ${shellQuote(jail)} banip ${shellQuote(ip.trim())} 2>&1`;
}

export function buildUnbanIpCommand(jail: string, ip: string, useSudo = false, sudoPass?: string): string {
  if (!isValidJailName(jail)) throw new Error('Nama jail tidak valid.');
  if (!isValidCidrOrIp(ip)) throw new Error('Alamat IP tidak valid.');
  const { auth, sudo } = buildSudoParts(useSudo, sudoPass);
  return `${auth ? `${auth} ; ` : ''}${sudo}fail2ban-client set ${shellQuote(jail)} unbanip ${shellQuote(ip.trim())} 2>&1`;
}

export function buildUnbanAllCommand(jail: string | 'all', useSudo = false, sudoPass?: string): string {
  const { auth, sudo } = buildSudoParts(useSudo, sudoPass);
  if (jail === 'all') {
    return `${auth ? `${auth} ; ` : ''}${sudo}fail2ban-client unban --all 2>&1`;
  }
  if (!isValidJailName(jail)) throw new Error('Nama jail tidak valid.');
  return `${auth ? `${auth} ; ` : ''}${sudo}fail2ban-client set ${shellQuote(jail)} unbanip --all 2>&1 || true`;
}

// ==================== CONFIG CRUD COMMANDS ====================

export function buildSaveDefaultConfigCommand(
  config: Fail2banDefaultConfig,
  existingJailLocal: string,
  useSudo = false,
  sudoPass?: string,
): string {
  if (!isValidDuration(config.bantime)) throw new Error('Format bantime tidak valid (contoh: 10m, 1h, 1d, -1).');
  if (!isValidDuration(config.findtime)) throw new Error('Format findtime tidak valid (contoh: 10m, 1h).');
  if (!Number.isFinite(config.maxretry) || config.maxretry < 1) throw new Error('maxretry minimal 1.');
  if (!isValidBackend(config.backend)) throw new Error('Backend log tidak valid.');
  if (!isValidBanAction(config.banaction)) throw new Error('banaction tidak valid.');
  const igCheck = validateIgnoreIpList(config.ignoreip);
  if (!igCheck.valid) throw new Error(`ignoreip tidak valid: ${igCheck.invalidEntries.join(', ')}`);

  const content = serializeDefaultConfigToJailLocal(config, existingJailLocal);
  return buildSafeWriteConfigCommand('/etc/fail2ban/jail.local', content, useSudo, sudoPass);
}

export function buildSaveJailConfigCommand(
  jail: Fail2banJailConfig,
  useSudo = false,
  sudoPass?: string,
): string {
  if (!isValidJailName(jail.name)) throw new Error('Nama jail tidak valid.');
  if (jail.port && !isValidPortSpec(jail.port)) throw new Error('Format port tidak valid.');
  if (jail.filter && !isValidFilterName(jail.filter)) throw new Error('Nama filter tidak valid.');
  if (jail.logpath && !isValidLogPath(jail.logpath)) throw new Error('Format logpath harus path absolut yang aman.');
  if (jail.bantime && !isValidDuration(jail.bantime)) throw new Error('Format bantime tidak valid.');
  if (jail.findtime && !isValidDuration(jail.findtime)) throw new Error('Format findtime tidak valid.');
  if (jail.ignoreip) {
    const igCheck = validateIgnoreIpList(jail.ignoreip);
    if (!igCheck.valid) throw new Error(`ignoreip tidak valid: ${igCheck.invalidEntries.join(', ')}`);
  }

  const target = `/etc/fail2ban/jail.d/99-boba-${jail.name.trim()}.local`;
  const content = serializeJailDropIn(jail);
  return buildSafeWriteConfigCommand(target, content, useSudo, sudoPass);
}

export function buildDeleteJailDropInCommand(jailName: string, useSudo = false, sudoPass?: string): string {
  if (!isValidJailName(jailName)) throw new Error('Nama jail tidak valid.');
  const target = `/etc/fail2ban/jail.d/99-boba-${jailName.trim()}.local`;
  const { auth, sudo } = buildSudoParts(useSudo, sudoPass);
  return [
    ...(auth ? [auth] : []),
    `${sudo}rm -f ${shellQuote(target)}`,
    `${sudo}fail2ban-client reload 2>&1 || true`,
    'echo "JAIL_DELETED_OK"',
  ].join(' ; ');
}

export function buildReadConfigFileCommand(path: string, useSudo = false, sudoPass?: string): string {
  if (!isValidConfigFilePath(path)) throw new Error('Path file konfigurasi tidak diizinkan.');
  const { auth, sudo } = buildSudoParts(useSudo, sudoPass);
  return `${auth ? `${auth} ; ` : ''}${sudo}cat ${shellQuote(path)} 2>&1 || true`;
}

export function buildSaveRawConfigFileCommand(
  path: string,
  content: string,
  useSudo = false,
  sudoPass?: string,
): string {
  if (!isValidConfigFilePath(path)) throw new Error('Path file konfigurasi tidak diizinkan.');
  return buildSafeWriteConfigCommand(path, content, useSudo, sudoPass);
}

// ==================== FILTER CRUD & REGEX TEST ====================

export function buildReadFilterCommand(
  filterName: string,
  kind: 'conf' | 'local',
  useSudo = false,
  sudoPass?: string,
): string {
  if (!isValidFilterName(filterName)) throw new Error('Nama filter tidak valid.');
  const path = `/etc/fail2ban/filter.d/${filterName.trim()}.${kind}`;
  const { auth, sudo } = buildSudoParts(useSudo, sudoPass);
  return `${auth ? `${auth} ; ` : ''}${sudo}cat ${shellQuote(path)} 2>&1 || true`;
}

export function buildSaveFilterCommand(
  filterName: string,
  kind: 'conf' | 'local',
  content: string,
  useSudo = false,
  sudoPass?: string,
): string {
  if (!isValidFilterName(filterName)) throw new Error('Nama filter tidak valid.');
  const path = `/etc/fail2ban/filter.d/${filterName.trim()}.${kind}`;
  return buildSafeWriteConfigCommand(path, content, useSudo, sudoPass);
}

export function buildDeleteFilterCommand(
  filterName: string,
  kind: 'conf' | 'local',
  useSudo = false,
  sudoPass?: string,
): string {
  if (!isValidFilterName(filterName)) throw new Error('Nama filter tidak valid.');
  const path = `/etc/fail2ban/filter.d/${filterName.trim()}.${kind}`;
  const { auth, sudo } = buildSudoParts(useSudo, sudoPass);
  return [
    ...(auth ? [auth] : []),
    `${sudo}rm -f ${shellQuote(path)}`,
    `${sudo}fail2ban-client reload 2>&1 || true`,
    'echo "FILTER_DELETED_OK"',
  ].join(' ; ');
}

export function buildRegexTestCommand(
  logSource: string,
  filterName: string,
  useSudo = false,
  sudoPass?: string,
): string {
  if (!isValidFilterName(filterName)) throw new Error('Nama filter tidak valid.');
  const src = logSource.trim();
  const isJournal = src === 'systemd-journal' || src === 'systemd';
  if (!isJournal && !isValidLogPath(src)) {
    throw new Error('Sumber log harus systemd-journal atau path file log absolut yang aman.');
  }
  const filterPath = `/etc/fail2ban/filter.d/${filterName.trim()}.conf`;
  const localFilterPath = `/etc/fail2ban/filter.d/${filterName.trim()}.local`;
  const { auth, sudo } = buildSudoParts(useSudo, sudoPass);
  const srcArg = isJournal ? 'systemd-journal' : shellQuote(src);
  return [
    ...(auth ? [auth] : []),
    `FPATH=${shellQuote(filterPath)} ; if ${sudo}test -f ${shellQuote(localFilterPath)} && ! ${sudo}test -f ${shellQuote(filterPath)}; then FPATH=${shellQuote(localFilterPath)}; fi`,
    `${sudo}fail2ban-regex --print-all-matched ${srcArg} "$FPATH" 2>&1 | head -n 120`,
  ].join(' ; ');
}

export function parseRegexTestOutput(rawOutput: string): Fail2banRegexTestResult {
  const raw = (rawOutput ?? '').replace(/\r\n/g, '\n');
  const failMatch = raw.match(/Failregex:\s*(\d+)\s*total/i);
  const ignMatch = raw.match(/Ignoreregex:\s*(\d+)\s*total/i);
  const linesMatch = raw.match(/Lines:\s*(\d+)\s*lines?,\s*(\d+)\s*ignored,\s*(\d+)\s*matched,\s*(\d+)\s*missed/i);

  const matched = linesMatch ? parseInt(linesMatch[3]!, 10) : failMatch ? parseInt(failMatch[1]!, 10) : 0;
  const ignored = linesMatch ? parseInt(linesMatch[2]!, 10) : ignMatch ? parseInt(ignMatch[1]!, 10) : 0;
  const missed = linesMatch ? parseInt(linesMatch[4]!, 10) : 0;
  const totalLines = linesMatch ? parseInt(linesMatch[1]!, 10) : 0;

  const sampleMatches: string[] = [];
  const sampleSection = raw.match(/Matched lines:([\s\S]*?)(?:\n\n|$)/i);
  if (sampleSection) {
    for (const l of sampleSection[1]!.split('\n')) {
      const t = l.trim();
      if (t) sampleMatches.push(t);
    }
  }

  return {
    matched,
    missed,
    ignored,
    totalLines,
    sampleMatches: sampleMatches.slice(0, 20),
    rawOutput: raw,
    ok: !/Traceback|ERROR|No such file|Cannot find|Unable to open/i.test(raw),
  };
}

// ==================== LOGS & BACKUP / RESTORE ====================

export function buildFail2banLogsCommand(lines = 100, useSudo = false, sudoPass?: string): string {
  const n = Math.min(500, Math.max(10, Math.floor(lines)));
  const { auth, sudo } = buildSudoParts(useSudo, sudoPass);
  return [
    ...(auth ? [auth] : []),
    `if ${sudo}test -f /var/log/fail2ban.log; then ${sudo}tail -n ${n} /var/log/fail2ban.log 2>&1; ` +
    `elif command -v journalctl >/dev/null 2>&1; then ${sudo}journalctl -u fail2ban -n ${n} --no-pager 2>&1; ` +
    `else echo "Log Fail2ban tidak ditemukan."; fi`,
  ].join(' ; ');
}

export function buildFail2banListBackupsCommand(useSudo = false, sudoPass?: string): string {
  const { auth, sudo } = buildSudoParts(useSudo, sudoPass);
  return [
    ...(auth ? [auth] : []),
    `if ${sudo}test -d ${shellQuote(FAIL2BAN_BACKUP_DIR)}; then ` +
    `${sudo}ls -lh --time-style=long-iso ${shellQuote(FAIL2BAN_BACKUP_DIR)}/fail2ban-backup-*.tar.gz 2>/dev/null || true; fi`,
  ].join(' ; ');
}

export function parseFail2banBackupList(rawOutput: string): Fail2banBackupItem[] {
  const items: Fail2banBackupItem[] = [];
  for (const line of (rawOutput ?? '').split('\n')) {
    const trimmed = line.trim();
    if (!trimmed) continue;
    const parts = trimmed.split(/\s+/);
    if (parts.length < 7) continue;
    const size = parts[4] || '';
    const date = parts[5] || '';
    const time = parts[6] || '';
    const fullPath = parts[parts.length - 1] || '';
    const filename = fullPath.split('/').pop() || '';
    if (isValidBackupFilename(filename)) {
      items.push({ filename, size, createdAt: `${date} ${time}`.trim() });
    }
  }
  return items.sort((a, b) => b.filename.localeCompare(a.filename));
}

export function buildFail2banCreateBackupCommand(useSudo = false, sudoPass?: string): string {
  const { auth, sudo } = buildSudoParts(useSudo, sudoPass);
  return [
    ...(auth ? [auth] : []),
    `${sudo}mkdir -p ${shellQuote(FAIL2BAN_BACKUP_DIR)}`,
    `TS=$(date +%Y%m%d-%H%M%S)`,
    `OUT=${shellQuote(FAIL2BAN_BACKUP_DIR)}/fail2ban-backup-\${TS}.tar.gz`,
    `${sudo}tar -czf "$OUT" -C /etc fail2ban 2>&1`,
    `echo "BACKUP_CREATED:$OUT"`,
  ].join(' ; ');
}

export function buildFail2banRestoreBackupCommand(filename: string, useSudo = false, sudoPass?: string): string {
  if (!isValidBackupFilename(filename)) throw new Error('Nama file backup tidak valid.');
  const { auth, sudo } = buildSudoParts(useSudo, sudoPass);
  const fullPath = `${FAIL2BAN_BACKUP_DIR}/${filename}`;
  return [
    ...(auth ? [auth] : []),
    `ARCHIVE=${shellQuote(fullPath)}`,
    `if ! ${sudo}test -f "$ARCHIVE"; then echo "File backup tidak ditemukan."; exit 1; fi`,
    `BAD=$(${sudo}tar -tzf "$ARCHIVE" 2>/dev/null | awk '{gsub(/^\\.\\//,""); if ($0 != "" && ($0 ~ /^\\// || $0 ~ /\\.\\./ || $0 ~ /\\\\/ || $0 !~ /^fail2ban(\\/|$)/)) print $0}' | head -n 5)`,
    `if [ -n "$BAD" ]; then echo "ARCHIVE_INVALID:$BAD"; exit 1; fi`,
    `${sudo}tar -xzf "$ARCHIVE" -C /etc 2>&1`,
    `${sudo}fail2ban-client -t 2>&1`,
    `${sudo}fail2ban-client reload 2>&1 || ${sudo}systemctl restart fail2ban 2>&1 || true`,
    `echo "BACKUP_RESTORED_OK"`,
  ].join(' ; ');
}

export function buildFail2banDeleteBackupCommand(filename: string, useSudo = false, sudoPass?: string): string {
  if (!isValidBackupFilename(filename)) throw new Error('Nama file backup tidak valid.');
  const { auth, sudo } = buildSudoParts(useSudo, sudoPass);
  return `${auth ? `${auth} ; ` : ''}${sudo}rm -f ${shellQuote(`${FAIL2BAN_BACKUP_DIR}/${filename}`)} && echo "BACKUP_DELETED_OK"`;
}
