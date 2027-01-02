import {
  encodeUtf8Base64,
  isValidDomainName,
  isValidHttpUrl,
  isValidNginxSiteName,
  isValidRemoteAbsPath,
  shellQuote,
  splitBase64Chunks,
} from './shellSafe.ts';

// ==================== TYPES ====================

export type ProxyEngine = 'nginx' | 'caddy' | 'none';
export type ProxySiteMode = 'proxy' | 'static' | 'php' | 'redirect';
export type NginxLayout = 'debian' | 'confd' | 'http.d';
export type ProxyServiceAction = 'start' | 'stop' | 'restart' | 'reload' | 'test';
export type ProxyLogSource =
  | 'nginx_error'
  | 'nginx_access'
  | 'nginx_journal'
  | 'caddy_journal'
  | 'caddy_log';

export interface ReverseProxySite {
  id: string;
  engine: 'nginx' | 'caddy';
  filename: string;
  configPath: string;
  enabled: boolean;
  domains: string[];
  mode: ProxySiteMode;
  upstreamUrl?: string;
  rootPath?: string;
  phpSocket?: string;
  redirectTarget?: string;
  redirectCode?: 301 | 302;
  sslEnabled: boolean;
  sslCertPath?: string;
  sslKeyPath?: string;
  websocketSupport: boolean;
  clientMaxBodySize?: string;
  forceHttps: boolean;
  gzipEnabled: boolean;
  securityHeaders: boolean;
  isManagedByBoba: boolean;
  serverBlockCount?: number;
  rawContent: string;
}

export interface CertbotCertificate {
  name: string;
  domains: string[];
  expiryDate: string;
  daysLeft: number | null;
  certPath: string;
  keyPath: string;
  keyType?: string;
  status: 'valid' | 'expiring' | 'expired' | 'invalid';
}

export interface ReverseProxyUpstreamHint {
  label: string;
  port: number;
  source: 'listening';
  address: string;
}

export interface ReverseProxyBackupItem {
  filename: string;
  size: string;
  createdAt: string;
}

export interface ReverseProxyStatus {
  primaryEngine: ProxyEngine;
  nginxInstalled: boolean;
  nginxVersion: string;
  nginxActive: boolean;
  nginxLayout: NginxLayout;
  nginxConfigOk: boolean;
  nginxConfigError?: string;
  caddyInstalled: boolean;
  caddyVersion: string;
  caddyActive: boolean;
  caddyConfigOk: boolean;
  caddyConfigError?: string;
  apacheActive: boolean;
  certbotInstalled: boolean;
  certbotVersion: string;
  certbotNginxPlugin: boolean;
  certbotError?: string;
  certbotSkipped?: boolean;
  renewalTimerActive: boolean;
  ipv6Available: boolean;
  phpFpmSockets: string[];
  configAccessDenied: boolean;
  sudoRequired: boolean;
  sitesTruncated: boolean;
  sites: ReverseProxySite[];
  certificates: CertbotCertificate[];
  upstreamHints: ReverseProxyUpstreamHint[];
  rawConfigFiles: string[];
  caddyfileRaw: string;
  errorMessage?: string;
}

export interface ReverseProxySiteDraft {
  engine: 'nginx' | 'caddy';
  siteName: string;
  domains: string[];
  mode: ProxySiteMode;
  upstreamUrl: string;
  rootPath: string;
  phpSocket: string;
  redirectTarget: string;
  redirectCode: 301 | 302;
  websocketSupport: boolean;
  clientMaxBodySize: string;
  forceHttps: boolean;
  gzipEnabled: boolean;
  securityHeaders: boolean;
  extraDirectives: string;
  enableImmediately: boolean;
}

export interface CertbotIssueOptions {
  domains: string[];
  email: string;
  method: 'nginx' | 'webroot';
  webrootPath?: string;
  redirectHttps: boolean;
  staging?: boolean;
}

// ==================== CONSTANTS ====================

export const PROXY_BACKUP_DIR = '/var/backups/boba-proxy';
export const NGINX_MAIN_CONF = '/etc/nginx/nginx.conf';
export const NGINX_SITES_AVAILABLE = '/etc/nginx/sites-available';
export const NGINX_SITES_ENABLED = '/etc/nginx/sites-enabled';
export const NGINX_CONF_D = '/etc/nginx/conf.d';
export const NGINX_HTTP_D = '/etc/nginx/http.d';
export const CADDYFILE_PATH = '/etc/caddy/Caddyfile';
export const BOBA_SITE_MARKER = '# Managed by BOBA';
export const MAX_PROXY_CONFIG_BYTES = 1_048_576; // 1 MiB safety cap

const IGNORED_LISTEN_PORTS = new Set([22, 25, 53, 80, 443, 465, 587, 993, 995]);
const MAX_CERTBOT_DOMAINS = 50;
const B64_CHUNK_SIZE = 48_000;

// ==================== SHARED HELPERS ====================

/**
 * Uses `sudo -n ` for non-interactive commands so password-protected sudo fails fast
 * instead of stalling on stdin until the 120s SSH timeout.
 */
function sudoPrefix(useSudo: boolean): string {
  return useSudo ? 'sudo -n ' : '';
}

function getNginxDropInDir(layout: NginxLayout): string {
  if (layout === 'debian') return NGINX_SITES_AVAILABLE;
  if (layout === 'http.d') return NGINX_HTTP_D;
  return NGINX_CONF_D;
}

function extractSection(raw: string, label: string): string {
  const startMarker = `---${label}---`;
  const endMarker = `---END_${label}---`;
  const startIdx = raw.indexOf(startMarker);
  if (startIdx === -1) return '';
  const bodyStart = startIdx + startMarker.length;
  const endIdx = raw.indexOf(endMarker, bodyStart);
  if (endIdx === -1) return raw.slice(bodyStart).replace(/\r\n/g, '\n').trim();
  return raw.slice(bodyStart, endIdx).replace(/\r\n/g, '\n').trim();
}

function stripInlineComment(line: string): string {
  let inSingle = false;
  let inDouble = false;
  let backslashes = 0;
  for (let i = 0; i < line.length; i++) {
    const ch = line[i]!;
    if (ch === '\\') {
      backslashes++;
      continue;
    }
    const escaped = backslashes % 2 === 1;
    backslashes = 0;
    if (!escaped) {
      if (ch === "'" && !inDouble) inSingle = !inSingle;
      else if (ch === '"' && !inSingle) inDouble = !inDouble;
      else if (ch === '#' && !inSingle && !inDouble) {
        return line.slice(0, i);
      }
    }
  }
  return line;
}

export function isValidMaxBodySize(value: string): boolean {
  const v = value.trim();
  if (!v) return true;
  return /^\d{1,5}[kKmMgG]?$/.test(v);
}

export function isValidEmail(value: string): boolean {
  if (!value || value !== value.trim() || /[\r\n\0\s'"`;|&<>(){}$\\]/.test(value)) return false;
  if (value.length > 254) return false;
  return /^[^\s@]+@[^\s@]+\.[^\s@]{2,}$/.test(value);
}

export function isValidProxyBackupFilename(filename: string): boolean {
  if (!filename || filename !== filename.trim() || filename.includes('/') || filename.includes('\\') || filename.includes('..')) {
    return false;
  }
  return /^proxy-backup-[a-zA-Z0-9._-]+\.tar\.gz$/.test(filename);
}

export function isValidProxyConfigPath(targetPath: string, engine?: 'nginx' | 'caddy'): boolean {
  if (!isValidRemoteAbsPath(targetPath)) return false;
  const isNginx = targetPath.startsWith('/etc/nginx/');
  const isCaddy = targetPath.startsWith('/etc/caddy/');
  if (engine === 'nginx') return isNginx;
  if (engine === 'caddy') return isCaddy;
  return isNginx || isCaddy;
}

export function isValidPhpSocket(value: string): boolean {
  if (!value || value !== value.trim() || /[\r\n\0]/.test(value)) return false;
  const cleaned = value.startsWith('unix:') ? value.slice(5) : value;
  if (cleaned.startsWith('/')) {
    return isValidRemoteAbsPath(cleaned);
  }
  const m = cleaned.match(/^([a-zA-Z0-9.\-]+):(\d{1,5})$/);
  if (!m) return false;
  const port = Number(m[2]);
  return port >= 1 && port <= 65535;
}

export function isValidCaddySiteId(value: string): boolean {
  if (!value || value !== value.trim() || /[\r\n\0]/.test(value)) return false;
  return /^[a-z0-9][a-z0-9_-]{0,63}$/.test(value);
}

function shortHash(str: string): string {
  let h = 5381;
  for (let i = 0; i < str.length; i++) {
    h = ((h << 5) + h + str.charCodeAt(i)) >>> 0;
  }
  return h.toString(36).slice(0, 5);
}

export function makeCaddySiteId(domains: string[], siteName?: string): string {
  const source = (siteName || domains[0] || 'site').trim().toLowerCase();
  const base = source
    .replace(/^\*\./, 'wildcard-')
    .replace(/[^a-z0-9_-]+/g, '-')
    .replace(/^-+|-+$/g, '')
    .slice(0, 42);
  // Include short hash when punctuation normalization could cause collisions (e.g. app.example.com vs app-example.com)
  const needsHash = /[.:,*]/.test(source);
  const suffix = needsHash ? `-${shortHash(source)}` : '';
  return `${base || 'site'}${suffix}`.slice(0, 63);
}

export function normalizeNginxFilename(siteName: string, layout: NginxLayout): string {
  const raw = siteName.trim().replace(/\.disabled$/, '');
  const cleaned = (layout === 'confd' || layout === 'http.d') && !raw.endsWith('.conf') ? `${raw}.conf` : raw;
  if (!isValidNginxSiteName(cleaned)) {
    throw new Error(`Nama file site tidak valid: ${siteName}`);
  }
  return cleaned;
}

export function validateSiteDraft(draft: ReverseProxySiteDraft): string[] {
  const errors: string[] = [];

  if (!draft.domains || draft.domains.length === 0) {
    errors.push('Minimal satu domain harus diisi.');
  } else {
    for (const d of draft.domains) {
      const ok = isValidDomainName(d.trim().toLowerCase(), {
        allowWildcard: draft.engine === 'caddy',
        allowLocalhost: true,
      });
      if (!ok) {
        errors.push(`Domain tidak valid: "${d}".`);
      }
    }
  }

  if (draft.engine === 'nginx') {
    const trimmed = draft.siteName.trim();
    if (!trimmed) {
      errors.push('Nama file site Nginx wajib diisi.');
    } else if (!isValidNginxSiteName(trimmed)) {
      errors.push('Nama file site hanya boleh berisi huruf, angka, titik, underscore, atau strip (tanpa "..", "/", atau akhiran .boba-bak/.boba-tmp).');
    }
  }

  if (draft.mode === 'proxy') {
    const url = draft.upstreamUrl.trim();
    if (!url || !isValidHttpUrl(url) || /[\s;{}'"`\\$]/.test(url)) {
      errors.push('Upstream URL tidak valid (contoh: http://127.0.0.1:3000).');
    }
  } else if (draft.mode === 'static') {
    if (!draft.rootPath.trim() || !isValidRemoteAbsPath(draft.rootPath.trim())) {
      errors.push('Root path statis harus path absolut yang valid (contoh: /var/www/html).');
    }
  } else if (draft.mode === 'php') {
    if (!draft.rootPath.trim() || !isValidRemoteAbsPath(draft.rootPath.trim())) {
      errors.push('Root path PHP harus path absolut yang valid (contoh: /var/www/app/public).');
    }
    if (!draft.phpSocket.trim() || !isValidPhpSocket(draft.phpSocket.trim())) {
      errors.push('PHP-FPM socket tidak valid (contoh: unix:/run/php/php8.3-fpm.sock atau 127.0.0.1:9000).');
    }
  } else if (draft.mode === 'redirect') {
    const target = draft.redirectTarget.trim();
    if (!target || !isValidHttpUrl(target) || /[\s;{}'"`\\$]/.test(target)) {
      errors.push('URL tujuan redirect tidak valid (contoh: https://example.com).');
    }
    if (draft.redirectCode !== 301 && draft.redirectCode !== 302) {
      errors.push('Kode redirect hanya boleh 301 atau 302.');
    }
  }

  if (!isValidMaxBodySize(draft.clientMaxBodySize)) {
    errors.push('Batas ukuran upload tidak valid (contoh: 50m, 100M, 1g).');
  }

  if (draft.extraDirectives.includes('\0')) {
    errors.push('Direktif tambahan mengandung karakter null yang tidak diizinkan.');
  }

  return errors;
}

export function createEmptyReverseProxyStatus(): ReverseProxyStatus {
  return {
    primaryEngine: 'none',
    nginxInstalled: false,
    nginxVersion: '',
    nginxActive: false,
    nginxLayout: 'debian',
    nginxConfigOk: false,
    caddyInstalled: false,
    caddyVersion: '',
    caddyActive: false,
    caddyConfigOk: false,
    apacheActive: false,
    certbotInstalled: false,
    certbotVersion: '',
    certbotNginxPlugin: false,
    renewalTimerActive: false,
    ipv6Available: true,
    phpFpmSockets: [],
    configAccessDenied: false,
    sudoRequired: false,
    sitesTruncated: false,
    sites: [],
    certificates: [],
    upstreamHints: [],
    rawConfigFiles: [],
    caddyfileRaw: '',
  };
}

// ==================== STATUS COLLECTOR ====================

export function buildProxyStatusCommand(
  useSudo = false,
  options?: { includeCertbot?: boolean },
): string {
  const s = sudoPrefix(useSudo);
  const includeCertbot = options?.includeCertbot ?? true;

  const lines = [
    'export PATH="$PATH:/usr/sbin:/sbin:/usr/local/sbin:/usr/local/bin:/snap/bin"',
    'echo "---ENGINES---"',
    ...(useSudo
      ? ['if sudo -n true 2>/dev/null; then echo "SUDO_REQUIRED=0"; else echo "SUDO_REQUIRED=1"; fi']
      : ['echo "SUDO_REQUIRED=0"']),
    'if [ -f /proc/net/if_inet6 ] && [ -s /proc/net/if_inet6 ]; then echo "IPV6_AVAILABLE=1"; else echo "IPV6_AVAILABLE=0"; fi',
    'if command -v nginx >/dev/null 2>&1; then',
    '  echo "NGINX_INSTALLED=1"',
    '  NV=$(nginx -v 2>&1 | head -n 1 | tr -d "\\r")',
    '  echo "NGINX_VERSION=$NV"',
    '  if (command -v systemctl >/dev/null 2>&1 && systemctl is-active --quiet nginx) || pgrep -x nginx >/dev/null 2>&1; then echo "NGINX_ACTIVE=1"; else echo "NGINX_ACTIVE=0"; fi',
    'else echo "NGINX_INSTALLED=0"; echo "NGINX_ACTIVE=0"; fi',
    `if ${s}test -d /etc/nginx/sites-available && ${s}test -d /etc/nginx/sites-enabled; then echo "NGINX_LAYOUT=debian"; elif ${s}test -d /etc/nginx/http.d; then echo "NGINX_LAYOUT=http.d"; else echo "NGINX_LAYOUT=confd"; fi`,
    'if command -v caddy >/dev/null 2>&1; then',
    '  echo "CADDY_INSTALLED=1"',
    '  CV=$(caddy version 2>&1 | head -n 1 | tr -d "\\r")',
    '  echo "CADDY_VERSION=$CV"',
    '  if (command -v systemctl >/dev/null 2>&1 && systemctl is-active --quiet caddy) || pgrep -x caddy >/dev/null 2>&1; then echo "CADDY_ACTIVE=1"; else echo "CADDY_ACTIVE=0"; fi',
    'else echo "CADDY_INSTALLED=0"; echo "CADDY_ACTIVE=0"; fi',
    'if (command -v systemctl >/dev/null 2>&1 && (systemctl is-active --quiet apache2 || systemctl is-active --quiet httpd)) || pgrep -x apache2 >/dev/null 2>&1 || pgrep -x httpd >/dev/null 2>&1; then echo "APACHE_ACTIVE=1"; else echo "APACHE_ACTIVE=0"; fi',
    'if command -v certbot >/dev/null 2>&1; then',
    '  echo "CERTBOT_INSTALLED=1"',
    '  CBV=$(certbot --version 2>&1 | head -n 1 | tr -d "\\r")',
    '  echo "CERTBOT_VERSION=$CBV"',
    ...(includeCertbot
      ? [`  if ${s}certbot plugins 2>/dev/null | grep -qi "nginx"; then echo "CERTBOT_NGINX=1"; else echo "CERTBOT_NGINX=0"; fi`]
      : ['  echo "CERTBOT_SKIPPED=1"']),
    'else echo "CERTBOT_INSTALLED=0"; echo "CERTBOT_NGINX=0"; fi',
    'if (command -v systemctl >/dev/null 2>&1 && (systemctl is-active --quiet certbot.timer || systemctl is-active --quiet certbot-renew.timer)) || ls /etc/cron.d/*certbot* >/dev/null 2>&1; then echo "RENEWAL_TIMER=1"; else echo "RENEWAL_TIMER=0"; fi',
    'ACCESS_DENIED=0',
    `if ${s}test -d /etc/nginx && ! ${s}test -r /etc/nginx/nginx.conf 2>/dev/null; then ACCESS_DENIED=1; fi`,
    `if ${s}test -f /etc/caddy/Caddyfile && ! ${s}test -r /etc/caddy/Caddyfile 2>/dev/null; then ACCESS_DENIED=1; fi`,
    'echo "ACCESS_DENIED=$ACCESS_DENIED"',
    'echo "---END_ENGINES---"',

    'echo "---NGINX_TEST---"',
    'if command -v nginx >/dev/null 2>&1; then',
    `  if OUT=$(${s}nginx -t 2>&1); then echo "RC=0"; else echo "RC=1"; fi`,
    '  printf "%s\\n" "$OUT"',
    'fi',
    'echo "---END_NGINX_TEST---"',

    'echo "---NGINX_ENABLED_LIST---"',
    `if ${s}test -d /etc/nginx/sites-enabled; then ${s}ls -1 /etc/nginx/sites-enabled 2>/dev/null || true; fi`,
    'echo "---END_NGINX_ENABLED_LIST---"',

    'SITES_TRUNCATED=0',
    'echo "---NGINX_SITES_AVAILABLE---"',
    'COUNT=0',
    `if ${s}test -d /etc/nginx/sites-available; then`,
    `  ${s}find /etc/nginx/sites-available -maxdepth 1 \\( -type f -o -type l \\) 2>/dev/null | sort > /tmp/.boba-pfiles-$$ || true`,
    '  while IFS= read -r f; do',
    '    [ -z "$f" ] && continue',
    '    if [ "$COUNT" -ge 50 ]; then SITES_TRUNCATED=1; break; fi',
    '    BASE=$(basename "$f")',
    '    case "$BASE" in *.boba-bak|*.boba-tmp|*.boba.bak|*.boba.tmp|.*) continue ;; esac',
    `    SIZE=$(${s}wc -c "$f" 2>/dev/null | awk '{print $1}')`,
    '    [ -z "$SIZE" ] && SIZE=0',
    '    [ "$SIZE" -gt 65536 ] 2>/dev/null && continue',
    '    COUNT=$((COUNT+1))',
    '    echo "<<<FILE:$f>>>"',
    `    ${s}cat "$f" 2>/dev/null || true`,
    '    echo ""',
    '    echo "<<<END_FILE>>>"',
    '  done < /tmp/.boba-pfiles-$$',
    '  rm -f /tmp/.boba-pfiles-$$',
    'fi',
    'echo "---END_NGINX_SITES_AVAILABLE---"',

    'echo "---NGINX_CONFD---"',
    'COUNT=0',
    'for _NGX_DIR in /etc/nginx/conf.d /etc/nginx/http.d; do',
    `  if ${s}test -d "$_NGX_DIR"; then`,
    `    ${s}find "$_NGX_DIR" -maxdepth 1 -type f \\( -name "*.conf" -o -name "*.conf.disabled" \\) 2>/dev/null | sort > /tmp/.boba-cfiles-$$ || true`,
    '    while IFS= read -r f; do',
    '      [ -z "$f" ] && continue',
    '      if [ "$COUNT" -ge 50 ]; then SITES_TRUNCATED=1; break; fi',
    `      SIZE=$(${s}wc -c "$f" 2>/dev/null | awk '{print $1}')`,
    '      [ -z "$SIZE" ] && SIZE=0',
    '      [ "$SIZE" -gt 65536 ] 2>/dev/null && continue',
    '      COUNT=$((COUNT+1))',
    '      echo "<<<FILE:$f>>>"',
    `      ${s}cat "$f" 2>/dev/null || true`,
    '      echo ""',
    '      echo "<<<END_FILE>>>"',
    '    done < /tmp/.boba-cfiles-$$',
    '    rm -f /tmp/.boba-cfiles-$$',
    '  fi',
    'done',
    'echo "SITES_TRUNCATED=$SITES_TRUNCATED"',
    'echo "---END_NGINX_CONFD---"',

    'echo "---CADDY_TEST---"',
    `if command -v caddy >/dev/null 2>&1 && ${s}test -f /etc/caddy/Caddyfile; then`,
    `  if OUT=$(${s}caddy validate --config /etc/caddy/Caddyfile --adapter caddyfile 2>&1); then echo "RC=0"; else echo "RC=1"; fi`,
    '  printf "%s\\n" "$OUT"',
    'fi',
    'echo "---END_CADDY_TEST---"',

    'echo "---CADDY_FILE---"',
    `if ${s}test -f /etc/caddy/Caddyfile; then ${s}head -c 262144 /etc/caddy/Caddyfile 2>/dev/null || true; fi`,
    'echo ""',
    'echo "---END_CADDY_FILE---"',

    'echo "---CERTBOT---"',
    ...(includeCertbot
      ? [`if command -v certbot >/dev/null 2>&1; then ${s}certbot certificates 2>&1 || true; fi`]
      : ['echo "CERTBOT_SKIPPED=1"']),
    'echo "---END_CERTBOT---"',

    'echo "---PHP_FPM---"',
    'for d in /run/php /var/run/php /var/run; do',
    '  if [ -d "$d" ]; then find "$d" -maxdepth 2 -type s -name "*php*fpm*.sock" 2>/dev/null || true; fi',
    'done | sort -u',
    'echo "---END_PHP_FPM---"',

    'echo "---PORTS---"',
    '(ss -tlnp 2>/dev/null || netstat -tlnp 2>/dev/null || true) | head -n 120',
    'echo "---END_PORTS---"',

    'echo "---RAW_FILES---"',
    `${s}test -f /etc/nginx/nginx.conf && echo "/etc/nginx/nginx.conf"`,
    `if ${s}test -d /etc/nginx/sites-available; then ${s}find /etc/nginx/sites-available -maxdepth 1 -type f 2>/dev/null | grep -Ev '\\.boba[-.]' | sort; fi`,
    `if ${s}test -d /etc/nginx/conf.d; then ${s}find /etc/nginx/conf.d -maxdepth 1 -type f \\( -name "*.conf" -o -name "*.conf.disabled" \\) 2>/dev/null | sort; fi`,
    `if ${s}test -d /etc/nginx/http.d; then ${s}find /etc/nginx/http.d -maxdepth 1 -type f \\( -name "*.conf" -o -name "*.conf.disabled" \\) 2>/dev/null | sort; fi`,
    `${s}test -f /etc/caddy/Caddyfile && echo "/etc/caddy/Caddyfile"`,
    'echo "---END_RAW_FILES---"',
  ];

  return lines.join('\n');
}

// ==================== PARSERS ====================

function splitTopLevelBlocks(content: string): Array<{ header: string; body: string; raw: string; prefixComment: string }> {
  const blocks: Array<{ header: string; body: string; raw: string; prefixComment: string }> = [];
  const lines = content.split(/\r?\n/);

  let depth = 0;
  let inSingleQuote = false;
  let inDoubleQuote = false;
  let headerBuf = '';
  let bodyBuf = '';
  let rawBuf = '';
  let pendingComments: string[] = [];

  for (let i = 0; i < lines.length; i++) {
    const line = lines[i]!;
    const trimmed = line.trim();

    if (depth === 0) {
      if (!trimmed) {
        if (!headerBuf.trim()) pendingComments = [];
        continue;
      }
      if (trimmed.startsWith('#')) {
        if (!headerBuf.trim()) pendingComments.push(trimmed);
        continue;
      }
    }

    let backslashes = 0;
    let inComment = false;
    for (let c = 0; c < line.length; c++) {
      const ch = line[c]!;
      if (ch === '\\') {
        backslashes++;
        if (depth > 0) {
          bodyBuf += ch;
          rawBuf += ch;
        } else {
          headerBuf += ch;
        }
        continue;
      }
      const escaped = backslashes % 2 === 1;
      backslashes = 0;

      if (!escaped && !inSingleQuote && !inDoubleQuote && ch === '#') {
        if (depth > 0) {
          bodyBuf += line.slice(c);
          rawBuf += line.slice(c);
        }
        inComment = true;
        break;
      }

      if (!escaped && ch === "'" && !inDoubleQuote) {
        inSingleQuote = !inSingleQuote;
      } else if (!escaped && ch === '"' && !inSingleQuote) {
        inDoubleQuote = !inDoubleQuote;
      } else if (!inSingleQuote && !inDoubleQuote) {
        if (ch === ';') {
          if (depth === 0) {
            // Reset accumulated header after top-level semicolon directive (e.g. proxy_cache_path ...;)
            headerBuf = '';
            pendingComments = [];
            continue;
          }
        } else if (ch === '{') {
          if (depth === 0) {
            rawBuf = `${headerBuf.trim()} {`;
            bodyBuf = '';
          } else {
            bodyBuf += ch;
            rawBuf += ch;
          }
          depth++;
          continue;
        } else if (ch === '}') {
          if (depth > 0) {
            depth--;
            if (depth === 0) {
              rawBuf += '}';
              blocks.push({
                header: headerBuf.trim().replace(/\s+/g, ' '),
                body: bodyBuf.trim(),
                raw: rawBuf,
                prefixComment: pendingComments.join('\n'),
              });
              headerBuf = '';
              bodyBuf = '';
              rawBuf = '';
              pendingComments = [];
              continue;
            }
            bodyBuf += ch;
            rawBuf += ch;
            continue;
          }
        }
      }

      if (depth > 0) {
        bodyBuf += ch;
        rawBuf += ch;
      } else {
        headerBuf += ch;
      }
    }

    if (depth > 0) {
      bodyBuf += '\n';
      rawBuf += '\n';
    } else if (!inComment && headerBuf.trim()) {
      headerBuf += ' ';
    }
  }

  return blocks;
}

export function parseNginxSiteContent(
  content: string,
  configPath: string,
  enabled: boolean,
): ReverseProxySite {
  const filename = configPath.split('/').pop() || configPath;
  const blocks = splitTopLevelBlocks(content);
  const serverBlocks = blocks.filter((b) => /^server\b/.test(b.header));

  const domainSet = new Set<string>();
  let upstreamUrl: string | undefined;
  let rootPath: string | undefined;
  let phpSocket: string | undefined;
  let redirectTarget: string | undefined;
  let redirectCode: 301 | 302 | undefined;
  let sslEnabled = false;
  let sslCertPath: string | undefined;
  let sslKeyPath: string | undefined;
  let clientMaxBodySize: string | undefined;
  let forceHttps = false;

  const targetBlocks = serverBlocks.length > 0
    ? serverBlocks
    : [{ header: 'server', body: content, raw: content, prefixComment: '' }];

  for (const block of targetBlocks) {
    const cleanBody = block.body
      .split(/\r?\n/)
      .map((l) => stripInlineComment(l))
      .join('\n');

    // server_name directive(s)
    const snRegex = /^\s*server_name\s+([^;]+);/gm;
    let m: RegExpExecArray | null;
    while ((m = snRegex.exec(cleanBody)) !== null) {
      const tokens = m[1]!.trim().split(/\s+/);
      for (const tok of tokens) {
        const cleaned = tok.trim();
        if (cleaned && cleaned !== '_') domainSet.add(cleaned);
      }
    }

    // Matches `listen 443 ssl;`, `listen [::]:443 ssl;`, `listen 8443 ssl;`, without crossing comments/newlines
    if (/^\s*listen\s+[^;#\n]*\bssl\b/im.test(cleanBody) || /^\s*ssl_certificate\s+/m.test(cleanBody)) {
      sslEnabled = true;
    }

    const certMatch = cleanBody.match(/^\s*ssl_certificate\s+([^;\s]+);/m);
    if (certMatch && !sslCertPath) sslCertPath = certMatch[1];

    const keyMatch = cleanBody.match(/^\s*ssl_certificate_key\s+([^;\s]+);/m);
    if (keyMatch && !sslKeyPath) sslKeyPath = keyMatch[1];

    const proxyMatch = cleanBody.match(/^\s*proxy_pass\s+([^;\s]+);/m);
    if (proxyMatch && !upstreamUrl) upstreamUrl = proxyMatch[1];

    const rootMatch = cleanBody.match(/^\s*root\s+([^;\s]+);/m);
    if (rootMatch && !rootPath) rootPath = rootMatch[1];

    const fcgiMatch = cleanBody.match(/^\s*fastcgi_pass\s+([^;\s]+);/m);
    if (fcgiMatch && !phpSocket) phpSocket = fcgiMatch[1];

    const bodySizeMatch = cleanBody.match(/^\s*client_max_body_size\s+([^;\s]+);/m);
    if (bodySizeMatch && !clientMaxBodySize) clientMaxBodySize = bodySizeMatch[1];

    const redirMatch = cleanBody.match(/^\s*return\s+(301|302)\s+([^;\s]+);/m);
    if (redirMatch) {
      const target = redirMatch[2]!;
      if (target.includes('https://$host') || target.includes('https://$server_name')) {
        forceHttps = true;
      } else if (!redirectTarget) {
        redirectCode = Number(redirMatch[1]) as 301 | 302;
        redirectTarget = target.replace(/\$request_uri$/, '');
      }
    }
  }

  let mode: ProxySiteMode = 'static';
  if (upstreamUrl) {
    mode = 'proxy';
  } else if (phpSocket) {
    mode = 'php';
  } else if (redirectTarget && !rootPath) {
    mode = 'redirect';
  } else if (rootPath) {
    mode = 'static';
  }

  const websocketSupport = /proxy_set_header\s+Upgrade\b/i.test(content);
  const gzipEnabled = /^\s*gzip\s+on\s*;/m.test(content);
  const securityHeaders = /X-Content-Type-Options/i.test(content) || /X-Frame-Options/i.test(content);
  const isManagedByBoba = content.includes(BOBA_SITE_MARKER);

  return {
    id: `nginx:${filename}`,
    engine: 'nginx',
    filename,
    configPath,
    enabled,
    domains: Array.from(domainSet),
    mode,
    upstreamUrl,
    rootPath,
    phpSocket,
    redirectTarget,
    redirectCode,
    sslEnabled,
    sslCertPath,
    sslKeyPath,
    websocketSupport,
    clientMaxBodySize,
    forceHttps,
    gzipEnabled,
    securityHeaders,
    isManagedByBoba,
    serverBlockCount: serverBlocks.length || 1,
    rawContent: content,
  };
}

export function parseCaddyBlocks(content: string): ReverseProxySite[] {
  const sites: ReverseProxySite[] = [];
  if (!content || !content.trim()) return sites;

  const blocks = splitTopLevelBlocks(content);
  const usedIds = new Set<string>();

  for (let idx = 0; idx < blocks.length; idx++) {
    const b = blocks[idx]!;
    const header = b.header.trim();
    if (!header || header.startsWith('(') || header.startsWith('@')) continue;

    const rawTokens = header
      .split(/[\s,]+/)
      .map((t) => t.trim())
      .filter(Boolean);
    if (rawTokens.length === 0) continue;

    const domains = rawTokens.map((t) => t.replace(/^https?:\/\//i, '').replace(/\/.*$/, '')).filter(Boolean);
    const hasHttpOnly = rawTokens.every((t) => /^http:\/\//i.test(t));
    const hasPortOnly = domains.every((d) => /^:(\d+|80)$/.test(d) || d === 'localhost' || /^127\.0\.0\.1:\d+$/.test(d));
    const hasTlsInternal = /^\s*tls\s+internal\b/m.test(b.body);

    const markerMatch = b.prefixComment.match(/^#\s*BEGIN BOBA SITE\s+([a-z0-9][a-z0-9_-]{0,63})[ \t]*$/m);
    let siteId = markerMatch ? markerMatch[1]! : makeCaddySiteId(domains, `caddy-${idx + 1}`);
    if (usedIds.has(siteId)) {
      let n = 2;
      while (usedIds.has(`${siteId}-${n}`)) n++;
      siteId = `${siteId}-${n}`;
    }
    usedIds.add(siteId);
    const isManagedByBoba = Boolean(markerMatch) || b.prefixComment.includes(BOBA_SITE_MARKER);

    // Handle optional matcher token on reverse_proxy / php_fastcgi (`reverse_proxy /api/* 127.0.0.1:3000 127.0.0.1:3001`)
    const rpLineMatch = b.body.match(/^\s*reverse_proxy\s+([^\r\n{]+)/m);
    let upstreamUrl: string | undefined;
    if (rpLineMatch) {
      const tokens = rpLineMatch[1]!.trim().split(/\s+/).filter((t) => t && !t.startsWith('/') && !t.startsWith('@'));
      if (tokens[0]) {
        upstreamUrl = /^https?:\/\//i.test(tokens[0]) ? tokens[0] : `http://${tokens[0]}`;
      }
    }

    const rootMatch = b.body.match(/^\s*root\s+(?:\*\s+)?([^\s{]+)/m);
    const phpLineMatch = b.body.match(/^\s*php_fastcgi\s+([^\r\n{]+)/m);
    let phpSocket: string | undefined;
    if (phpLineMatch) {
      const tokens = phpLineMatch[1]!.trim().split(/\s+/).filter((t) => t && !t.startsWith('/') && !t.startsWith('@'));
      if (tokens[0]) phpSocket = tokens[0];
    }

    const redirMatch = b.body.match(/^\s*redir\s+([^\s{]+)(?:\s+(301|302|permanent|temporary))?/m);
    const bodySizeMatch = b.body.match(/max_size\s+([0-9]+[kKmMgG][bB]?)/m);

    const rootPath = rootMatch ? rootMatch[1] : undefined;
    const redirectTarget = redirMatch ? redirMatch[1]!.replace(/\{uri\}$/, '') : undefined;
    const redirectCode: 301 | 302 | undefined = redirMatch
      ? redirMatch[2] === '302' || redirMatch[2] === 'temporary'
        ? 302
        : 301
      : undefined;

    let mode: ProxySiteMode = 'static';
    if (upstreamUrl) mode = 'proxy';
    else if (phpSocket) mode = 'php';
    else if (redirectTarget && !rootPath) mode = 'redirect';

    const sslEnabled =
      !hasHttpOnly &&
      !hasPortOnly &&
      !hasTlsInternal &&
      domains.some((d) => d !== 'localhost' && !d.startsWith(':') && !/^127\.0\.0\.1(?::\d+)?$/.test(d));
    const gzipEnabled = /^\s*encode\s+.*(gzip|zstd)/m.test(b.body);
    const securityHeaders = /X-Content-Type-Options|X-Frame-Options/i.test(b.body);

    const fullRaw = b.prefixComment ? `${b.prefixComment}\n${b.raw}` : b.raw;
    sites.push({
      id: siteId,
      engine: 'caddy',
      filename: 'Caddyfile',
      configPath: CADDYFILE_PATH,
      enabled: true,
      domains,
      mode,
      upstreamUrl,
      rootPath,
      phpSocket,
      redirectTarget,
      redirectCode,
      sslEnabled,
      websocketSupport: mode === 'proxy',
      clientMaxBodySize: bodySizeMatch ? bodySizeMatch[1]!.replace(/[bB]$/, '') : undefined,
      forceHttps: sslEnabled,
      gzipEnabled,
      securityHeaders,
      isManagedByBoba,
      serverBlockCount: 1,
      rawContent: fullRaw,
    });
  }

  return sites;
}

export function parseCertbotCertificates(output: string, nowMs: number = Date.now()): CertbotCertificate[] {
  if (!output || !output.trim()) return [];
  const certs: CertbotCertificate[] = [];
  const blocks = output.split(/(?=Certificate Name:\s*)/);

  for (const block of blocks) {
    const nameMatch = block.match(/Certificate Name:\s*(\S+)/);
    if (!nameMatch) continue;
    const name = nameMatch[1]!.trim();

    const domainsMatch = block.match(/Domains:\s*([^\r\n]+)/);
    const domains = domainsMatch
      ? domainsMatch[1]!.trim().split(/\s+/).filter(Boolean)
      : [];

    const keyTypeMatch = block.match(/Key Type:\s*(\S+)/);
    const certPathMatch = block.match(/Certificate Path:\s*([^\r\n]+)/);
    const keyPathMatch = block.match(/Private Key Path:\s*([^\r\n]+)/);
    const expiryMatch = block.match(/Expiry Date:\s*([^\r\n(]+)(?:\(([^)]+)\))?/);

    const expiryDate = expiryMatch ? expiryMatch[1]!.trim() : '';
    const expiryNote = expiryMatch && expiryMatch[2] ? expiryMatch[2].trim() : '';

    let daysLeft: number | null = null;
    if (expiryDate) {
      // Handle `2027-03-01 12:00:00+00:00` and `2027-03-01 12:00:00 UTC`
      const normalized = expiryDate
        .replace(/^(\d{4}-\d{2}-\d{2})\s+/, '$1T')
        .replace(/\s+UTC$/i, 'Z');
      const parsed = Date.parse(normalized);
      if (!Number.isNaN(parsed)) {
        daysLeft = Math.floor((parsed - nowMs) / 86_400_000);
      }
    }
    if (daysLeft === null && expiryNote) {
      const daysMatch = expiryNote.match(/VALID:\s*(\d+)\s*days?/i);
      if (daysMatch) daysLeft = Number(daysMatch[1]);
    }

    let status: CertbotCertificate['status'] = 'valid';
    if (/EXPIRED/i.test(expiryNote) || (daysLeft !== null && daysLeft < 0)) {
      status = 'expired';
    } else if (/INVALID/i.test(expiryNote)) {
      status = 'invalid';
    } else if (daysLeft !== null && daysLeft < 14) {
      status = 'expiring';
    }

    certs.push({
      name,
      domains,
      expiryDate,
      daysLeft,
      certPath: certPathMatch ? certPathMatch[1]!.trim() : '',
      keyPath: keyPathMatch ? keyPathMatch[1]!.trim() : '',
      keyType: keyTypeMatch ? keyTypeMatch[1]!.trim() : undefined,
      status,
    });
  }

  return certs;
}

export function parseUpstreamHints(portsOutput: string): ReverseProxyUpstreamHint[] {
  if (!portsOutput || !portsOutput.trim()) return [];
  const seen = new Map<number, { isIpv6Only: boolean; procName: string }>();

  for (const line of portsOutput.split(/\r?\n/)) {
    if (!/LISTEN/i.test(line)) continue;
    const addrMatch = line.match(
      /(\[::ffff:127\.0\.0\.1\]|127\.0\.0\.1|0\.0\.0\.0|\[::\]|\[::1\]|\*|::):(\d{1,5})\b/,
    );
    if (!addrMatch) continue;
    const hostToken = addrMatch[1]!;
    const port = Number(addrMatch[2]);
    if (!Number.isInteger(port) || port < 1 || port > 65535) continue;
    if (IGNORED_LISTEN_PORTS.has(port)) continue;

    const procMatch = line.match(/users:\(\("([^"]+)"/);
    const procName = procMatch ? procMatch[1]! : 'app';
    const isIpv6Only = hostToken === '[::1]';
    const existing = seen.get(port);
    if (!existing) {
      seen.set(port, { isIpv6Only, procName });
    } else if (!isIpv6Only && existing.isIpv6Only) {
      seen.set(port, { isIpv6Only: false, procName: procName || existing.procName });
    }
  }

  return Array.from(seen.entries())
    .map(([port, info]) => ({
      label: `${info.procName} (:${port})`,
      port,
      source: 'listening' as const,
      address: info.isIpv6Only ? `http://[::1]:${port}` : `http://127.0.0.1:${port}`,
    }))
    .sort((a, b) => a.port - b.port);
}

function parseDelimitedFiles(block: string): Array<{ path: string; content: string }> {
  const files: Array<{ path: string; content: string }> = [];
  const regex = /<<<FILE:([^>]+)>>>\n([\s\S]*?)<<<END_FILE>>>/g;
  let m: RegExpExecArray | null;
  while ((m = regex.exec(block)) !== null) {
    files.push({
      path: m[1]!.trim(),
      content: m[2]!.replace(/\n$/, ''),
    });
  }
  return files;
}

export function parseProxyStatus(raw: string, nowMs: number = Date.now()): ReverseProxyStatus {
  const status = createEmptyReverseProxyStatus();
  if (!raw || !raw.trim()) return status;

  const engines = extractSection(raw, 'ENGINES');
  const kv = new Map<string, string>();
  for (const line of engines.split('\n')) {
    const eq = line.indexOf('=');
    if (eq > 0) {
      kv.set(line.slice(0, eq).trim(), line.slice(eq + 1).trim());
    }
  }

  status.nginxInstalled = kv.get('NGINX_INSTALLED') === '1';
  status.nginxVersion = kv.get('NGINX_VERSION') || '';
  status.nginxActive = kv.get('NGINX_ACTIVE') === '1';
  const layoutVal = kv.get('NGINX_LAYOUT');
  status.nginxLayout = layoutVal === 'debian' ? 'debian' : layoutVal === 'http.d' ? 'http.d' : 'confd';
  status.caddyInstalled = kv.get('CADDY_INSTALLED') === '1';
  status.caddyVersion = kv.get('CADDY_VERSION') || '';
  status.caddyActive = kv.get('CADDY_ACTIVE') === '1';
  status.apacheActive = kv.get('APACHE_ACTIVE') === '1';
  status.certbotInstalled = kv.get('CERTBOT_INSTALLED') === '1';
  status.certbotVersion = kv.get('CERTBOT_VERSION') || '';
  status.certbotSkipped = kv.get('CERTBOT_SKIPPED') === '1';
  status.certbotNginxPlugin = kv.get('CERTBOT_NGINX') === '1';
  status.renewalTimerActive = kv.get('RENEWAL_TIMER') === '1';
  status.ipv6Available = kv.get('IPV6_AVAILABLE') !== '0';
  status.configAccessDenied = kv.get('ACCESS_DENIED') === '1';
  status.sudoRequired = kv.get('SUDO_REQUIRED') === '1';

  if (status.nginxInstalled && (status.nginxActive || !status.caddyActive)) {
    status.primaryEngine = 'nginx';
  } else if (status.caddyInstalled) {
    status.primaryEngine = 'caddy';
  } else {
    status.primaryEngine = 'none';
  }

  const nginxTest = extractSection(raw, 'NGINX_TEST');
  if (nginxTest) {
    const lines = nginxTest.split('\n');
    status.nginxConfigOk = lines[0]?.trim() === 'RC=0';
    if (!status.nginxConfigOk) {
      status.nginxConfigError = lines.slice(1).join('\n').trim();
    }
  }

  const caddyTest = extractSection(raw, 'CADDY_TEST');
  if (caddyTest) {
    const lines = caddyTest.split('\n');
    status.caddyConfigOk = lines[0]?.trim() === 'RC=0';
    if (!status.caddyConfigOk) {
      status.caddyConfigError = lines.slice(1).join('\n').trim();
    }
  }

  const enabledNames = new Set(
    extractSection(raw, 'NGINX_ENABLED_LIST')
      .split('\n')
      .map((s) => s.trim())
      .filter(Boolean),
  );

  const sites: ReverseProxySite[] = [];
  const availableFiles = parseDelimitedFiles(extractSection(raw, 'NGINX_SITES_AVAILABLE'));
  for (const f of availableFiles) {
    const base = f.path.split('/').pop() || f.path;
    sites.push(parseNginxSiteContent(f.content, f.path, enabledNames.has(base)));
  }

  const confdRaw = extractSection(raw, 'NGINX_CONFD');
  if (/^SITES_TRUNCATED=1$/m.test(confdRaw)) {
    status.sitesTruncated = true;
  }
  const confdFiles = parseDelimitedFiles(confdRaw);
  for (const f of confdFiles) {
    const base = f.path.split('/').pop() || f.path;
    const isEnabled = !base.endsWith('.disabled');
    sites.push(parseNginxSiteContent(f.content, f.path, isEnabled));
  }

  const caddyRaw = extractSection(raw, 'CADDY_FILE');
  status.caddyfileRaw = caddyRaw;
  if (caddyRaw) {
    sites.push(...parseCaddyBlocks(caddyRaw));
  }

  status.sites = sites;

  const certbotRaw = extractSection(raw, 'CERTBOT');
  if (certbotRaw.includes('CERTBOT_SKIPPED=1')) {
    status.certbotSkipped = true;
  } else {
    if (/permission denied|must be run as root|sudo/i.test(certbotRaw)) {
      status.certbotError = certbotRaw.trim().slice(0, 300);
    }
    status.certificates = parseCertbotCertificates(certbotRaw, nowMs);
  }

  status.phpFpmSockets = extractSection(raw, 'PHP_FPM')
    .split('\n')
    .map((s) => s.trim())
    .filter((s) => s.endsWith('.sock'));
  status.upstreamHints = parseUpstreamHints(extractSection(raw, 'PORTS'));
  status.rawConfigFiles = extractSection(raw, 'RAW_FILES')
    .split('\n')
    .map((s) => s.trim())
    .filter((s) => s.startsWith('/etc/'));

  return status;
}

// ==================== CONFIG GENERATORS ====================

export function generateNginxServerBlock(
  draft: ReverseProxySiteDraft,
  options?: { ipv6Enabled?: boolean },
): string {
  const errors = validateSiteDraft({ ...draft, engine: 'nginx' });
  if (errors.length > 0) {
    throw new Error(errors.join(' '));
  }

  const ipv6Enabled = options?.ipv6Enabled ?? true;
  const domains = draft.domains.map((d) => d.trim().toLowerCase()).join(' ');
  const lines: string[] = [
    BOBA_SITE_MARKER,
    'server {',
    '    listen 80;',
    ...(ipv6Enabled ? ['    listen [::]:80;'] : []),
    `    server_name ${domains};`,
    '',
  ];

  if (draft.clientMaxBodySize.trim()) {
    lines.push(`    client_max_body_size ${draft.clientMaxBodySize.trim()};`);
  }

  if (draft.gzipEnabled) {
    lines.push(
      '    gzip on;',
      '    gzip_types text/plain text/css application/json application/javascript text/xml application/xml image/svg+xml;',
      '    gzip_min_length 1024;',
    );
  }

  if (draft.securityHeaders) {
    lines.push(
      '    add_header X-Frame-Options "SAMEORIGIN" always;',
      '    add_header X-Content-Type-Options "nosniff" always;',
      '    add_header Referrer-Policy "strict-origin-when-cross-origin" always;',
    );
  }

  if (draft.mode === 'proxy') {
    const upstream = draft.upstreamUrl.trim();
    const isHttpsUpstream = /^https:\/\//i.test(upstream);
    lines.push('', '    location / {');
    if (draft.websocketSupport) {
      lines.push(
        '        set $boba_conn "close";',
        '        if ($http_upgrade != "") {',
        '            set $boba_conn "upgrade";',
        '        }',
      );
    }
    lines.push(
      `        proxy_pass ${upstream};`,
      ...(isHttpsUpstream ? ['        proxy_ssl_server_name on;'] : []),
      '        proxy_http_version 1.1;',
      '        proxy_set_header Host $host;',
      '        proxy_set_header X-Real-IP $remote_addr;',
      '        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;',
      '        proxy_set_header X-Forwarded-Proto $scheme;',
    );
    if (draft.websocketSupport) {
      lines.push(
        '        proxy_set_header Upgrade $http_upgrade;',
        '        proxy_set_header Connection $boba_conn;',
      );
    }
    lines.push(
      '        proxy_read_timeout 60s;',
      '        proxy_send_timeout 60s;',
      '    }',
    );
  } else if (draft.mode === 'static') {
    const root = draft.rootPath.trim();
    lines.push(
      '',
      `    root ${root};`,
      '    index index.html index.htm;',
      '',
      '    location / {',
      '        try_files $uri $uri/ =404;',
      '    }',
      '',
      '    location ~ /\\.(?!well-known).* {',
      '        deny all;',
      '    }',
    );
  } else if (draft.mode === 'php') {
    const root = draft.rootPath.trim();
    const sock = draft.phpSocket.trim();
    const fastcgiTarget = sock.startsWith('/') ? `unix:${sock}` : sock;
    lines.push(
      '',
      `    root ${root};`,
      '    index index.php index.html index.htm;',
      '',
      '    location / {',
      '        try_files $uri $uri/ /index.php?$query_string;',
      '    }',
      '',
      '    location ~ \\.php$ {',
      '        try_files $fastcgi_script_name =404;',
      '        include fastcgi_params;',
      '        fastcgi_param SCRIPT_FILENAME $realpath_root$fastcgi_script_name;',
      `        fastcgi_pass ${fastcgiTarget};`,
      '        fastcgi_read_timeout 60s;',
      '    }',
      '',
      '    location ~ /\\.(?!well-known).* {',
      '        deny all;',
      '    }',
    );
  } else if (draft.mode === 'redirect') {
    const target = draft.redirectTarget.trim().replace(/\/+$/, '');
    const code = draft.redirectCode === 302 ? 302 : 301;
    lines.push('', `    return ${code} ${target}$request_uri;`);
  }

  const extra = draft.extraDirectives.trim();
  if (extra) {
    lines.push('');
    for (const l of extra.split(/\r?\n/)) {
      lines.push(`    ${l}`);
    }
  }

  lines.push('}', '');
  return lines.join('\n');
}

export function generateCaddySiteBlock(draft: ReverseProxySiteDraft, siteId?: string): string {
  const errors = validateSiteDraft({ ...draft, engine: 'caddy' });
  if (errors.length > 0) {
    throw new Error(errors.join(' '));
  }

  const id = siteId && isValidCaddySiteId(siteId) ? siteId : makeCaddySiteId(draft.domains, draft.siteName);
  const domains = draft.domains.map((d) => d.trim().toLowerCase()).join(', ');
  const lines: string[] = [
    `# BEGIN BOBA SITE ${id}`,
    BOBA_SITE_MARKER,
    `${domains} {`,
  ];

  if (draft.gzipEnabled) {
    lines.push('    encode zstd gzip');
  }

  if (draft.clientMaxBodySize.trim()) {
    const sz = draft.clientMaxBodySize.trim().toUpperCase().replace(/([KMG])$/, '$1B');
    lines.push('    request_body {', `        max_size ${sz}`, '    }');
  }

  if (draft.securityHeaders) {
    lines.push(
      '    header {',
      '        X-Frame-Options "SAMEORIGIN"',
      '        X-Content-Type-Options "nosniff"',
      '        Referrer-Policy "strict-origin-when-cross-origin"',
      '    }',
    );
  }

  if (draft.mode === 'proxy') {
    lines.push(`    reverse_proxy ${draft.upstreamUrl.trim()}`);
  } else if (draft.mode === 'static') {
    lines.push(`    root * ${draft.rootPath.trim()}`, '    file_server');
  } else if (draft.mode === 'php') {
    const sock = draft.phpSocket.trim();
    const phpTarget = sock.startsWith('/') ? `unix/${sock}` : sock.startsWith('unix:') ? `unix/${sock.slice(5)}` : sock;
    lines.push(`    root * ${draft.rootPath.trim()}`, `    php_fastcgi ${phpTarget}`, '    file_server');
  } else if (draft.mode === 'redirect') {
    const kind = draft.redirectCode === 302 ? 'temporary' : 'permanent';
    const target = draft.redirectTarget.trim().replace(/\/+$/, '');
    lines.push(`    redir ${target}{uri} ${kind}`);
  }

  const extra = draft.extraDirectives.trim();
  if (extra) {
    for (const l of extra.split(/\r?\n/)) {
      lines.push(`    ${l}`);
    }
  }

  lines.push('}', `# END BOBA SITE ${id}`);
  return lines.join('\n');
}

export function upsertCaddySiteInContent(existingContent: string, siteId: string, block: string): string {
  if (!isValidCaddySiteId(siteId)) {
    throw new Error(`Site ID Caddy tidak valid: ${siteId}`);
  }
  const normalized = (existingContent || '').replace(/\r\n/g, '\n');
  const escapedId = siteId.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  // Strict end-of-line anchor so `app` never matches `app-api`
  const markerRe = new RegExp(
    `^[ \\t]*#\\s*BEGIN BOBA SITE\\s+${escapedId}[ \\t]*$[\\s\\S]*?^[ \\t]*#\\s*END BOBA SITE\\s+${escapedId}[ \\t]*$`,
    'm',
  );
  if (markerRe.test(normalized)) {
    return `${normalized.replace(markerRe, block).trimEnd()}\n`;
  }
  const prefix = normalized.trimEnd();
  return prefix ? `${prefix}\n\n${block}\n` : `${block}\n`;
}

export function removeCaddySiteFromContent(existingContent: string, siteId: string): string {
  if (!isValidCaddySiteId(siteId)) {
    throw new Error(`Site ID Caddy tidak valid: ${siteId}`);
  }
  const normalized = (existingContent || '').replace(/\r\n/g, '\n');
  const escapedId = siteId.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const markerRe = new RegExp(
    `\\n?^[ \\t]*#\\s*BEGIN BOBA SITE\\s+${escapedId}[ \\t]*$[\\s\\S]*?^[ \\t]*#\\s*END BOBA SITE\\s+${escapedId}[ \\t]*$\\n?`,
    'm',
  );
  if (!markerRe.test(normalized)) {
    throw new Error(`Blok site "${siteId}" tidak ditemukan dengan marker BOBA. Gunakan editor Raw Config.`);
  }
  return `${normalized.replace(markerRe, '\n\n').replace(/\n{3,}/g, '\n\n').trim()}\n`;
}

// ==================== ATOMIC COMMAND BUILDERS ====================

function buildValidateSnippet(engine: 'nginx' | 'caddy', s: string): string {
  if (engine === 'nginx') {
    return `${s}nginx -t 2>&1`;
  }
  return `${s}caddy validate --config ${shellQuote(CADDYFILE_PATH)} --adapter caddyfile 2>&1`;
}

function buildReloadServiceSnippet(engine: 'nginx' | 'caddy', s: string): string {
  if (engine === 'nginx') {
    return [
      `if command -v systemctl >/dev/null 2>&1 && [ -d /run/systemd/system ]; then`,
      `  RELOAD_OUT=$(${s}systemctl reload nginx 2>&1) || { echo "PROXY_RELOAD_FAILED"; echo "$RELOAD_OUT"; exit 1; }`,
      `elif command -v service >/dev/null 2>&1; then`,
      `  RELOAD_OUT=$(${s}service nginx reload 2>&1 || ${s}nginx -s reload 2>&1) || { echo "PROXY_RELOAD_FAILED"; echo "$RELOAD_OUT"; exit 1; }`,
      `elif command -v rc-service >/dev/null 2>&1; then`,
      `  RELOAD_OUT=$(${s}rc-service nginx reload 2>&1 || ${s}nginx -s reload 2>&1) || { echo "PROXY_RELOAD_FAILED"; echo "$RELOAD_OUT"; exit 1; }`,
      `else`,
      `  RELOAD_OUT=$(${s}nginx -s reload 2>&1) || { echo "PROXY_RELOAD_FAILED"; echo "$RELOAD_OUT"; exit 1; }`,
      `fi`,
    ].join('\n');
  }
  return [
    `if command -v systemctl >/dev/null 2>&1 && [ -d /run/systemd/system ]; then`,
    `  RELOAD_OUT=$(${s}systemctl reload caddy 2>&1 || ${s}caddy reload --config ${shellQuote(CADDYFILE_PATH)} 2>&1) || { echo "PROXY_RELOAD_FAILED"; echo "$RELOAD_OUT"; exit 1; }`,
    `elif command -v service >/dev/null 2>&1; then`,
    `  RELOAD_OUT=$(${s}service caddy reload 2>&1 || ${s}caddy reload --config ${shellQuote(CADDYFILE_PATH)} 2>&1) || { echo "PROXY_RELOAD_FAILED"; echo "$RELOAD_OUT"; exit 1; }`,
    `elif command -v rc-service >/dev/null 2>&1; then`,
    `  RELOAD_OUT=$(${s}rc-service caddy reload 2>&1 || ${s}caddy reload --config ${shellQuote(CADDYFILE_PATH)} 2>&1) || { echo "PROXY_RELOAD_FAILED"; echo "$RELOAD_OUT"; exit 1; }`,
    `else`,
    `  RELOAD_OUT=$(${s}caddy reload --config ${shellQuote(CADDYFILE_PATH)} 2>&1) || { echo "PROXY_RELOAD_FAILED"; echo "$RELOAD_OUT"; exit 1; }`,
    `fi`,
  ].join('\n');
}

function buildPreservePermSnippet(bakVar: string, tmpVar: string, s: string): string {
  return [
    `if [ "$HAD_OLD" = "1" ]; then`,
    `  if ${s}chmod --reference=${bakVar} ${tmpVar} 2>/dev/null; then`,
    `    ${s}chown --reference=${bakVar} ${tmpVar} 2>/dev/null || true`,
    `  elif command -v stat >/dev/null 2>&1; then`,
    `    _PERM=$(${s}stat -c '%a' ${bakVar} 2>/dev/null || true)`,
    `    _OWN=$(${s}stat -c '%u:%g' ${bakVar} 2>/dev/null || true)`,
    `    [ -n "$_PERM" ] && ${s}chmod "$_PERM" ${tmpVar} || true`,
    `    [ -n "$_OWN" ] && ${s}chown "$_OWN" ${tmpVar} || true`,
    `  fi`,
    `else`,
    `  ${s}chmod 644 ${tmpVar}`,
    `fi`,
  ].join('\n');
}

function buildAtomicWriteAndTestScript(params: {
  targetPath: string;
  content: string;
  engine: 'nginx' | 'caddy';
  useSudo: boolean;
  extraBeforeValidate?: string[];
  extraRollback?: string[];
  extraAfterSuccess?: string[];
}): string {
  const { targetPath, content, engine, useSudo } = params;
  const bytes = new TextEncoder().encode(content).byteLength;
  if (bytes > MAX_PROXY_CONFIG_BYTES) {
    throw new Error(`Ukuran konfigurasi melebihi batas 1 MiB (${bytes} byte).`);
  }
  const s = sudoPrefix(useSudo);
  const b64 = encodeUtf8Base64(content);
  const chunks = splitBase64Chunks(b64, B64_CHUNK_SIZE);
  const dirPath = targetPath.slice(0, targetPath.lastIndexOf('/'));
  const qTarget = shellQuote(targetPath);
  const qDir = shellQuote(dirPath);

  const lines: string[] = [
    'set -e',
    'umask 077',
    `if ! command -v base64 >/dev/null 2>&1; then echo "PROXY_WRITE_FAILED:base64_missing"; exit 1; fi`,
    `${s}mkdir -p ${qDir}`,
    `_B64=$(${s}mktemp ${qDir}/.boba-b64.XXXXXX)`,
    `_TMP=$(${s}mktemp ${qDir}/.boba-tmp.XXXXXX)`,
    `_BAK=""`,
    'HAD_OLD=0',
    `trap '${s}rm -f -- "$_B64" "$_TMP"' EXIT`,
    ...(chunks.length === 0
      ? [`${s}sh -c ': > "$1"' _ "$_B64"`]
      : chunks.map((chunk, i) =>
          i === 0
            ? `printf '%s' ${shellQuote(chunk)} | ${s}tee "$_B64" >/dev/null`
            : `printf '%s' ${shellQuote(chunk)} | ${s}tee -a "$_B64" >/dev/null`,
        )),
    `if ! ${s}sh -c 'base64 -d "$1" > "$2"' _ "$_B64" "$_TMP"; then echo "PROXY_WRITE_FAILED:base64_decode"; exit 1; fi`,
    `${s}rm -f -- "$_B64"`,
    `if ${s}test -f ${qTarget}; then`,
    '  HAD_OLD=1',
    `  _BAK=$(${s}mktemp ${qDir}/.boba-bak.XXXXXX)`,
    `  ${s}cp -a ${qTarget} "$_BAK"`,
    'fi',
    buildPreservePermSnippet('"$_BAK"', '"$_TMP"', s),
    `if ! ${s}mv -f -- "$_TMP" ${qTarget}; then [ -n "$_BAK" ] && ${s}rm -f -- "$_BAK"; echo "PROXY_WRITE_FAILED:mv"; exit 1; fi`,
    ...(params.extraBeforeValidate ?? []),
    `if ! TEST_OUT=$(${buildValidateSnippet(engine, s)}); then`,
    '  echo "PROXY_TEST_FAILED"',
    '  echo "$TEST_OUT"',
    ...(params.extraRollback ?? []),
    `  if [ "$HAD_OLD" = "1" ] && [ -n "$_BAK" ]; then ${s}mv -f -- "$_BAK" ${qTarget}; else ${s}rm -f -- ${qTarget}; fi`,
    '  exit 1',
    'fi',
    ...(params.extraAfterSuccess ?? []),
    `[ -n "$_BAK" ] && ${s}rm -f -- "$_BAK" || true`,
    buildReloadServiceSnippet(engine, s),
    'echo "PROXY_SAVED_OK"',
  ];

  return lines.join('\n');
}

/**
 * Returns one or more commands when a config exceeds Linux's single-argv MAX_ARG_STRLEN.
 * Callers execute every command sequentially; single-chunk configs run in 1 call.
 */
export function buildChunkedSaveRawConfigCommands(
  targetPath: string,
  content: string,
  engine: 'nginx' | 'caddy',
  useSudo = false,
): string[] {
  if (!isValidProxyConfigPath(targetPath, engine)) {
    throw new Error(`Path konfigurasi tidak diizinkan: ${targetPath}`);
  }
  const b64 = encodeUtf8Base64(content);
  const chunks = splitBase64Chunks(b64, B64_CHUNK_SIZE);
  if (chunks.length <= 1) {
    return [buildSaveRawConfigCommand(targetPath, content, engine, useSudo)];
  }
  const s = sudoPrefix(useSudo);
  const dirPath = targetPath.slice(0, targetPath.lastIndexOf('/'));
  const qDir = shellQuote(dirPath);
  const qTarget = shellQuote(targetPath);
  const stageVar = `${dirPath}/.boba-stage-${Date.now()}`;
  const qStage = shellQuote(stageVar);

  const cmds: string[] = [
    [
      'set -e',
      'umask 077',
      `${s}mkdir -p ${qDir}`,
      `if ${s}test -e ${qStage} || ${s}test -L ${qStage}; then echo "PROXY_WRITE_FAILED:stage_exists"; exit 1; fi`,
      `printf '%s' ${shellQuote(chunks[0]!)} | ${s}tee ${qStage} >/dev/null`,
      'echo "STAGE_OK"',
    ].join('\n'),
  ];
  for (let i = 1; i < chunks.length; i++) {
    cmds.push(
      `set -e\nprintf '%s' ${shellQuote(chunks[i]!)} | ${s}tee -a ${qStage} >/dev/null\necho "STAGE_OK"`,
    );
  }
  cmds.push(
    [
      'set -e',
      'umask 077',
      `_TMP=$(${s}mktemp ${qDir}/.boba-tmp.XXXXXX)`,
      '_BAK=""',
      'HAD_OLD=0',
      `trap '${s}rm -f -- ${qStage} "$_TMP"' EXIT`,
      `if ! ${s}sh -c 'base64 -d "$1" > "$2"' _ ${qStage} "$_TMP"; then echo "PROXY_WRITE_FAILED:base64_decode"; exit 1; fi`,
      `${s}rm -f -- ${qStage}`,
      `if ${s}test -f ${qTarget}; then HAD_OLD=1; _BAK=$(${s}mktemp ${qDir}/.boba-bak.XXXXXX); ${s}cp -a ${qTarget} "$_BAK"; fi`,
      buildPreservePermSnippet('"$_BAK"', '"$_TMP"', s),
      `if ! ${s}mv -f -- "$_TMP" ${qTarget}; then [ -n "$_BAK" ] && ${s}rm -f -- "$_BAK"; echo "PROXY_WRITE_FAILED:mv"; exit 1; fi`,
      `if ! TEST_OUT=$(${buildValidateSnippet(engine, s)}); then echo "PROXY_TEST_FAILED"; echo "$TEST_OUT"; if [ "$HAD_OLD" = "1" ] && [ -n "$_BAK" ]; then ${s}mv -f -- "$_BAK" ${qTarget}; else ${s}rm -f -- ${qTarget}; fi; exit 1; fi`,
      `[ -n "$_BAK" ] && ${s}rm -f -- "$_BAK" || true`,
      buildReloadServiceSnippet(engine, s),
      'echo "PROXY_SAVED_OK"',
    ].join('\n'),
  );
  return cmds;
}

export function buildUpsertNginxSiteCommand(
  draft: ReverseProxySiteDraft,
  layout: NginxLayout,
  useSudo = false,
  options?: { ipv6Enabled?: boolean },
): string {
  const s = sudoPrefix(useSudo);
  const content = generateNginxServerBlock(draft, options);
  const filename = normalizeNginxFilename(draft.siteName, layout);
  const targetDir = getNginxDropInDir(layout);
  const targetPath = `${targetDir}/${filename}`;
  const enabledLink = `${NGINX_SITES_ENABLED}/${filename}`;
  const disabledPath = `${targetPath}.disabled`;

  const extraBeforeValidate: string[] = [];
  const extraRollback: string[] = [];
  const extraAfterSuccess: string[] = [];

  if (layout === 'debian') {
    extraBeforeValidate.push(
      'HAD_LINK=0',
      `if ${s}test -L ${shellQuote(enabledLink)} || ${s}test -e ${shellQuote(enabledLink)}; then HAD_LINK=1; fi`,
      draft.enableImmediately
        ? `${s}mkdir -p ${shellQuote(NGINX_SITES_ENABLED)} && ${s}ln -sf ${shellQuote(targetPath)} ${shellQuote(enabledLink)}`
        : `${s}rm -f ${shellQuote(enabledLink)}`,
    );
    extraRollback.push(
      draft.enableImmediately
        ? `  if [ "$HAD_LINK" = "0" ]; then ${s}rm -f ${shellQuote(enabledLink)}; fi`
        : `  if [ "$HAD_LINK" = "1" ]; then ${s}ln -sf ${shellQuote(targetPath)} ${shellQuote(enabledLink)}; fi`,
    );
  } else {
    // conf.d / http.d: avoid duplicate active+disabled copies when editing a disabled site
    extraBeforeValidate.push(
      'HAD_DISABLED=0',
      `if ${s}test -f ${shellQuote(disabledPath)}; then HAD_DISABLED=1; ${s}mv -f -- ${shellQuote(disabledPath)} ${shellQuote(`${disabledPath}.boba-old`)}; fi`,
    );
    extraRollback.push(
      `  if [ "$HAD_DISABLED" = "1" ]; then ${s}mv -f -- ${shellQuote(`${disabledPath}.boba-old`)} ${shellQuote(disabledPath)} || true; fi`,
    );
    extraAfterSuccess.push(
      `${s}rm -f -- ${shellQuote(`${disabledPath}.boba-old`)} || true`,
    );
    if (!draft.enableImmediately) {
      extraBeforeValidate.push(`${s}mv -f -- ${shellQuote(targetPath)} ${shellQuote(disabledPath)}`);
      extraRollback.push(`${s}mv -f -- ${shellQuote(disabledPath)} ${shellQuote(targetPath)} || true`);
    }
  }

  return buildAtomicWriteAndTestScript({
    targetPath,
    content,
    engine: 'nginx',
    useSudo,
    extraBeforeValidate,
    extraRollback,
    extraAfterSuccess,
  });
}

export function buildToggleNginxSiteCommand(
  site: Pick<ReverseProxySite, 'filename' | 'configPath' | 'enabled'>,
  layout: NginxLayout,
  nextEnabled: boolean,
  useSudo = false,
): string {
  const s = sudoPrefix(useSudo);
  if (!isValidProxyConfigPath(site.configPath, 'nginx')) {
    throw new Error(`Path config Nginx tidak valid: ${site.configPath}`);
  }
  const base = site.filename.replace(/\.disabled$/, '');
  if (!isValidNginxSiteName(base)) {
    throw new Error(`Nama file site tidak valid: ${site.filename}`);
  }

  if (layout === 'debian' && site.configPath.startsWith(`${NGINX_SITES_AVAILABLE}/`)) {
    const linkPath = `${NGINX_SITES_ENABLED}/${base}`;
    const qLink = shellQuote(linkPath);
    const qTarget = shellQuote(`${NGINX_SITES_AVAILABLE}/${base}`);
    if (nextEnabled) {
      return [
        'set -e',
        `${s}ln -sf ${qTarget} ${qLink}`,
        `if ! TEST_OUT=$(${s}nginx -t 2>&1); then ${s}rm -f ${qLink}; echo "PROXY_TEST_FAILED"; echo "$TEST_OUT"; exit 1; fi`,
        buildReloadServiceSnippet('nginx', s),
        'echo "PROXY_SAVED_OK"',
      ].join('\n');
    }
    return [
      'set -e',
      `${s}rm -f ${qLink}`,
      `if ! TEST_OUT=$(${s}nginx -t 2>&1); then ${s}ln -sf ${qTarget} ${qLink}; echo "PROXY_TEST_FAILED"; echo "$TEST_OUT"; exit 1; fi`,
      buildReloadServiceSnippet('nginx', s),
      'echo "PROXY_SAVED_OK"',
    ].join('\n');
  }

  // conf.d / http.d layout: preserve actual parent dir from configPath
  const parentDir = site.configPath.slice(0, site.configPath.lastIndexOf('/')) || getNginxDropInDir(layout);
  const enabledPath = `${parentDir}/${base.endsWith('.conf') ? base : `${base}.conf`}`;
  const disabledPath = `${enabledPath}.disabled`;
  const fromPath = nextEnabled ? disabledPath : enabledPath;
  const toPath = nextEnabled ? enabledPath : disabledPath;

  return [
    'set -e',
    `if ! ${s}test -f ${shellQuote(fromPath)}; then echo "PROXY_WRITE_FAILED:file_not_found"; exit 1; fi`,
    `${s}mv ${shellQuote(fromPath)} ${shellQuote(toPath)}`,
    `if ! TEST_OUT=$(${s}nginx -t 2>&1); then ${s}mv ${shellQuote(toPath)} ${shellQuote(fromPath)}; echo "PROXY_TEST_FAILED"; echo "$TEST_OUT"; exit 1; fi`,
    buildReloadServiceSnippet('nginx', s),
    'echo "PROXY_SAVED_OK"',
  ].join('\n');
}

export function buildDeleteNginxSiteCommand(
  site: Pick<ReverseProxySite, 'filename' | 'configPath'>,
  layout: NginxLayout,
  useSudo = false,
): string {
  const s = sudoPrefix(useSudo);
  if (!isValidProxyConfigPath(site.configPath, 'nginx')) {
    throw new Error(`Path config Nginx tidak valid: ${site.configPath}`);
  }
  const base = site.filename.replace(/\.disabled$/, '');
  if (!isValidNginxSiteName(base)) {
    throw new Error(`Nama file site tidak valid: ${site.filename}`);
  }
  const qTarget = shellQuote(site.configPath);
  const linkPath = `${NGINX_SITES_ENABLED}/${base}`;
  const qLink = shellQuote(linkPath);
  const bakPath = `${PROXY_BACKUP_DIR}/deleted-${base}-${Date.now()}.bak`;
  const qBak = shellQuote(bakPath);
  const hasLinkCheck = layout === 'debian' && site.configPath.startsWith(`${NGINX_SITES_AVAILABLE}/`);

  return [
    'set -e',
    `${s}mkdir -p ${shellQuote(PROXY_BACKUP_DIR)}`,
    `if ${s}test -f ${qTarget}; then ${s}cp -a ${qTarget} ${qBak}; fi`,
    ...(hasLinkCheck
      ? [`HAD_LINK=0; if ${s}test -L ${qLink} || ${s}test -e ${qLink}; then HAD_LINK=1; fi`, `${s}rm -f ${qLink}`]
      : []),
    `${s}rm -f ${qTarget}`,
    `if ! TEST_OUT=$(${s}nginx -t 2>&1); then echo "PROXY_TEST_FAILED"; echo "$TEST_OUT"; if ${s}test -f ${qBak}; then ${s}mv ${qBak} ${qTarget}; fi; ${hasLinkCheck ? `if [ "$HAD_LINK" = "1" ]; then ${s}ln -sf ${qTarget} ${qLink}; fi;` : ''} exit 1; fi`,
    buildReloadServiceSnippet('nginx', s),
    'echo "PROXY_DELETED_OK"',
  ].join('\n');
}

export function buildSaveRawConfigCommand(
  targetPath: string,
  content: string,
  engine: 'nginx' | 'caddy',
  useSudo = false,
): string {
  if (!isValidProxyConfigPath(targetPath, engine)) {
    throw new Error(`Path konfigurasi tidak diizinkan: ${targetPath}`);
  }
  return buildAtomicWriteAndTestScript({
    targetPath,
    content,
    engine,
    useSudo,
  });
}

export function buildUpsertCaddySiteCommand(
  existingCaddyfile: string,
  draft: ReverseProxySiteDraft,
  siteId?: string,
  useSudo = false,
): string {
  const id = siteId && isValidCaddySiteId(siteId) ? siteId : makeCaddySiteId(draft.domains, draft.siteName);
  const block = generateCaddySiteBlock(draft, id);
  const updated = upsertCaddySiteInContent(existingCaddyfile, id, block);
  return buildSaveRawConfigCommand(CADDYFILE_PATH, updated, 'caddy', useSudo);
}

export function buildDeleteCaddySiteCommand(
  existingCaddyfile: string,
  siteId: string,
  useSudo = false,
): string {
  const updated = removeCaddySiteFromContent(existingCaddyfile, siteId);
  return buildSaveRawConfigCommand(CADDYFILE_PATH, updated, 'caddy', useSudo);
}

export function buildReadProxyFileCommand(targetPath: string, useSudo = false): string {
  if (!isValidProxyConfigPath(targetPath)) {
    throw new Error(`Path file tidak diizinkan: ${targetPath}`);
  }
  const s = sudoPrefix(useSudo);
  return `${s}cat ${shellQuote(targetPath)}`;
}

// ==================== INSTALL, SERVICE & CERTBOT ====================

export function buildInstallProxyCommand(
  engine: 'nginx' | 'caddy',
  includeCertbot: boolean,
  useSudo = false,
): string {
  const s = sudoPrefix(useSudo);
  const pkgs = engine === 'nginx'
    ? (includeCertbot ? 'nginx certbot python3-certbot-nginx' : 'nginx')
    : (includeCertbot ? 'caddy certbot' : 'caddy');

  const lines: string[] = [
    'set -e',
    'if command -v apt-get >/dev/null 2>&1; then',
    `  ${s}env DEBIAN_FRONTEND=noninteractive apt-get update -y`,
    `  ${s}env DEBIAN_FRONTEND=noninteractive apt-get install -y ${pkgs}`,
    'elif command -v dnf >/dev/null 2>&1; then',
    `  ${s}dnf install -y epel-release 2>/dev/null || true`,
    `  ${s}dnf install -y ${pkgs}`,
    'elif command -v yum >/dev/null 2>&1; then',
    `  ${s}yum install -y epel-release 2>/dev/null || true`,
    `  ${s}yum install -y ${pkgs}`,
    'elif command -v apk >/dev/null 2>&1; then',
    `  ${s}apk add --no-cache ${engine === 'nginx' && includeCertbot ? 'nginx certbot certbot-nginx' : pkgs}`,
    'elif command -v pacman >/dev/null 2>&1; then',
    `  ${s}pacman -Sy --noconfirm ${engine === 'nginx' && includeCertbot ? 'nginx certbot certbot-nginx' : pkgs}`,
    'else',
    '  echo "PROXY_INSTALL_FAILED:unsupported_package_manager"',
    '  exit 1',
    'fi',
    'if command -v systemctl >/dev/null 2>&1 && [ -d /run/systemd/system ]; then',
    `  ${s}systemctl enable --now ${engine} 2>&1 || true`,
    'elif command -v rc-update >/dev/null 2>&1; then',
    `  ${s}rc-update add ${engine} default 2>&1 || true`,
    `  ${s}rc-service ${engine} start 2>&1 || true`,
    'elif command -v service >/dev/null 2>&1; then',
    `  ${s}service ${engine} start 2>&1 || true`,
    'fi',
    'echo "PROXY_INSTALL_OK"',
  ];
  return lines.join('\n');
}

export function buildInstallCertbotOnlyCommand(engine: ProxyEngine, useSudo = false): string {
  const s = sudoPrefix(useSudo);
  const aptPkgs = engine === 'nginx' ? 'certbot python3-certbot-nginx' : 'certbot';
  const alpinePkgs = engine === 'nginx' ? 'certbot certbot-nginx' : 'certbot';
  return [
    'set -e',
    'if command -v apt-get >/dev/null 2>&1; then',
    `  ${s}env DEBIAN_FRONTEND=noninteractive apt-get update -y`,
    `  ${s}env DEBIAN_FRONTEND=noninteractive apt-get install -y ${aptPkgs}`,
    'elif command -v dnf >/dev/null 2>&1; then',
    `  ${s}dnf install -y epel-release 2>/dev/null || true`,
    `  ${s}dnf install -y ${aptPkgs}`,
    'elif command -v yum >/dev/null 2>&1; then',
    `  ${s}yum install -y epel-release 2>/dev/null || true`,
    `  ${s}yum install -y ${aptPkgs}`,
    'elif command -v apk >/dev/null 2>&1; then',
    `  ${s}apk add --no-cache ${alpinePkgs}`,
    'elif command -v pacman >/dev/null 2>&1; then',
    `  ${s}pacman -Sy --noconfirm ${alpinePkgs}`,
    'else',
    '  echo "PROXY_INSTALL_FAILED:unsupported_package_manager"',
    '  exit 1',
    'fi',
    'echo "PROXY_INSTALL_OK"',
  ].join('\n');
}

export function buildProxyServiceCommand(
  engine: 'nginx' | 'caddy',
  action: ProxyServiceAction,
  useSudo = false,
): string {
  const s = sudoPrefix(useSudo);
  if (action === 'test') {
    return [
      `if OUT=$(${buildValidateSnippet(engine, s)}); then`,
      '  echo "$OUT"',
      '  echo "PROXY_TEST_OK"',
      'else',
      '  echo "$OUT"',
      '  echo "PROXY_TEST_FAILED"',
      '  exit 1',
      'fi',
    ].join('\n');
  }
  const reloadFallback =
    action === 'reload'
      ? engine === 'nginx'
        ? ` || ${s}nginx -s reload 2>&1`
        : ` || ${s}caddy reload --config ${shellQuote(CADDYFILE_PATH)} 2>&1`
      : '';
  return [
    'if command -v systemctl >/dev/null 2>&1 && [ -d /run/systemd/system ]; then',
    `  if ${s}systemctl ${action} ${engine} 2>&1${reloadFallback}; then echo "PROXY_SERVICE_OK"; else echo "PROXY_SERVICE_FAILED"; exit 1; fi`,
    'elif command -v service >/dev/null 2>&1; then',
    `  if ${s}service ${engine} ${action} 2>&1${reloadFallback}; then echo "PROXY_SERVICE_OK"; else echo "PROXY_SERVICE_FAILED"; exit 1; fi`,
    'elif command -v rc-service >/dev/null 2>&1; then',
    `  if ${s}rc-service ${engine} ${action} 2>&1${reloadFallback}; then echo "PROXY_SERVICE_OK"; else echo "PROXY_SERVICE_FAILED"; exit 1; fi`,
    'else',
    `  echo "PROXY_SERVICE_FAILED:no_init_system"; exit 1`,
    'fi',
  ].join('\n');
}

export function buildCertbotIssueCommand(opts: CertbotIssueOptions, useSudo = false): string {
  const s = sudoPrefix(useSudo);
  if (!opts.domains || opts.domains.length === 0 || opts.domains.length > MAX_CERTBOT_DOMAINS) {
    throw new Error('Daftar domain Certbot harus berisi 1 sampai 50 domain.');
  }
  const validDomains: string[] = [];
  for (const d of opts.domains) {
    const cleaned = d.trim().toLowerCase();
    if (!isValidDomainName(cleaned)) {
      throw new Error(`Domain tidak valid untuk Certbot HTTP-01: "${d}". Wildcard membutuhkan DNS-01.`);
    }
    validDomains.push(cleaned);
  }
  if (!isValidEmail(opts.email.trim())) {
    throw new Error('Alamat email Let\'s Encrypt tidak valid.');
  }
  if (opts.method === 'webroot' && (!opts.webrootPath || !isValidRemoteAbsPath(opts.webrootPath.trim()))) {
    throw new Error('Path webroot tidak valid.');
  }

  const args = [
    `${s}certbot`,
    opts.method === 'nginx' ? '--nginx' : 'certonly --webroot',
    ...(opts.method === 'webroot' ? ['-w', shellQuote(opts.webrootPath!.trim())] : []),
    '--non-interactive',
    '--agree-tos',
    '--email',
    shellQuote(opts.email.trim()),
    ...(opts.staging ? ['--staging'] : []),
    ...(opts.method === 'nginx' ? (opts.redirectHttps ? ['--redirect'] : ['--no-redirect']) : []),
    ...validDomains.flatMap((d) => ['-d', shellQuote(d)]),
  ];

  return [
    `if ${args.join(' ')} 2>&1; then`,
    '  echo "CERTBOT_OK"',
    'else',
    '  echo "CERTBOT_FAILED"',
    '  exit 1',
    'fi',
  ].join('\n');
}

export function buildCertbotRenewCommand(dryRun: boolean, certName?: string, useSudo = false): string {
  const s = sudoPrefix(useSudo);
  const args = [`${s}certbot`, 'renew'];
  if (dryRun) args.push('--dry-run');
  if (certName && certName.trim()) {
    if (!isValidNginxSiteName(certName.trim())) {
      throw new Error(`Nama sertifikat tidak valid: ${certName}`);
    }
    args.push('--cert-name', shellQuote(certName.trim()));
  }
  return [
    `if ${args.join(' ')} 2>&1; then`,
    '  echo "CERTBOT_OK"',
    'else',
    '  echo "CERTBOT_FAILED"',
    '  exit 1',
    'fi',
  ].join('\n');
}

export function buildCertbotDeleteCommand(certName: string, useSudo = false): string {
  const s = sudoPrefix(useSudo);
  const name = certName.trim();
  if (!isValidNginxSiteName(name)) {
    throw new Error(`Nama sertifikat tidak valid: ${certName}`);
  }
  return [
    `if ${s}certbot delete --non-interactive --cert-name ${shellQuote(name)} 2>&1; then`,
    '  echo "CERTBOT_DELETED_OK"',
    'else',
    '  echo "CERTBOT_FAILED"',
    '  exit 1',
    'fi',
  ].join('\n');
}

// ==================== LOGS & BACKUPS ====================

export function buildProxyLogCommand(source: ProxyLogSource, lines = 200, useSudo = false): string {
  const s = sudoPrefix(useSudo);
  const n = Math.min(Math.max(Math.floor(lines || 200), 20), 2000);
  switch (source) {
    case 'nginx_error':
      return `${s}tail -n ${n} /var/log/nginx/error.log 2>&1 || echo "File /var/log/nginx/error.log tidak ditemukan."`;
    case 'nginx_access':
      return `${s}tail -n ${n} /var/log/nginx/access.log 2>&1 || echo "File /var/log/nginx/access.log tidak ditemukan."`;
    case 'nginx_journal':
      return `${s}journalctl -u nginx -n ${n} --no-pager 2>&1 || echo "Journalctl nginx tidak tersedia."`;
    case 'caddy_journal':
      return `${s}journalctl -u caddy -n ${n} --no-pager 2>&1 || echo "Journalctl caddy tidak tersedia."`;
    case 'caddy_log':
      return `${s}tail -n ${n} /var/log/caddy/access.log 2>&1 || echo "File /var/log/caddy/access.log tidak ditemukan."`;
  }
}

export function buildProxyListBackupsCommand(useSudo = false): string {
  const s = sudoPrefix(useSudo);
  return [
    `if ${s}test -d ${shellQuote(PROXY_BACKUP_DIR)}; then`,
    `  LC_ALL=C ${s}ls -lh ${shellQuote(PROXY_BACKUP_DIR)}/proxy-backup-*.tar.gz 2>/dev/null || true`,
    'fi',
  ].join('\n');
}

export function parseProxyBackupsList(output: string): ReverseProxyBackupItem[] {
  const items: ReverseProxyBackupItem[] = [];
  if (!output || !output.trim()) return items;
  for (const line of output.split(/\r?\n/)) {
    const trimmed = line.trim();
    if (!trimmed) continue;
    const match = trimmed.match(/proxy-backup-[a-zA-Z0-9._-]+\.tar\.gz/);
    if (!match) continue;
    const parts = trimmed.split(/\s+/);
    const size = parts.length >= 5 ? parts[4]! : '-';
    const createdAt = parts.length >= 8 ? `${parts[5]} ${parts[6]} ${parts[7]}` : '-';
    items.push({
      filename: match[0],
      size,
      createdAt,
    });
  }
  return items.sort((a, b) => b.filename.localeCompare(a.filename));
}

export function buildProxyCreateBackupCommand(useSudo = false): string {
  const s = sudoPrefix(useSudo);
  return [
    'set -e',
    `${s}mkdir -p ${shellQuote(PROXY_BACKUP_DIR)}`,
    'TS=$(date +%Y%m%d-%H%M%S)',
    `OUT=${shellQuote(PROXY_BACKUP_DIR)}/proxy-backup-\${TS}.tar.gz`,
    `if ${s}test -e "$OUT"; then OUT=${shellQuote(PROXY_BACKUP_DIR)}/proxy-backup-\${TS}-$$.tar.gz; fi`,
    'TARGETS=""',
    `${s}test -d /etc/nginx && TARGETS="$TARGETS nginx"`,
    `${s}test -d /etc/caddy && TARGETS="$TARGETS caddy"`,
    'if [ -z "$TARGETS" ]; then echo "BACKUP_FAILED:no_proxy_dirs"; exit 1; fi',
    `${s}tar -czf "$OUT" -C /etc $TARGETS 2>&1`,
    'echo "BACKUP_CREATED:$OUT"',
  ].join('\n');
}

export function buildProxyRestoreBackupCommand(
  filename: string,
  primaryEngine: ProxyEngine,
  useSudo = false,
): string {
  if (!isValidProxyBackupFilename(filename)) {
    throw new Error(`Nama file backup tidak valid: ${filename}`);
  }
  const s = sudoPrefix(useSudo);
  const fullPath = `${PROXY_BACKUP_DIR}/${filename}`;

  return [
    'set -e',
    `ARCHIVE=${shellQuote(fullPath)}`,
    `if ! ${s}test -f "$ARCHIVE"; then echo "BACKUP_NOT_FOUND"; exit 1; fi`,
    `if ! ${s}tar -tzf "$ARCHIVE" >/dev/null 2>&1; then echo "ARCHIVE_INVALID:corrupt_tar"; exit 1; fi`,
    // Reject path traversal, absolute paths, backslashes, or entries outside nginx/ and caddy/
    `BAD=$(${s}tar -tzf "$ARCHIVE" | awk '{gsub(/^\\.\\//,""); if ($0 != "" && ($0 ~ /^\\// || $0 ~ /\\.\\./ || $0 ~ /\\\\/ || $0 !~ /^(nginx|caddy)(\\/|$)/)) print $0}' | head -n 5)`,
    'if [ -n "$BAD" ]; then echo "ARCHIVE_INVALID:$BAD"; exit 1; fi',
    // Strictly block hardlinks/devices/FIFOs/sockets; allow symlinks ONLY inside Debian nginx sites-enabled/modules-enabled with safe targets
    `if ${s}tar -tvzf "$ARCHIVE" | grep -Eq '^[hcbps]'; then echo "ARCHIVE_INVALID:forbidden_entry_type"; exit 1; fi`,
    `BAD_LINK=$(${s}tar -tvzf "$ARCHIVE" | awk '/^l/ { line=$0; idx=index(line," -> "); if (idx==0) { print line; next } tgt=substr(line, idx+4); prefix=substr(line, 1, idx-1); n=split(prefix, a, /[[:space:]]+/); path=a[n]; sub(/^\\.\\//, "", path); if (tgt ~ /\\.\\./) { if (path ~ /^nginx\\/sites-enabled\\// && tgt ~ /^\\.\\.\\/sites-available\\/[^\\/]+$/) next; print line; next } if (path ~ /^nginx\\/sites-enabled\\// && tgt ~ /^\\/etc\\/nginx\\/sites-available\\/[^\\/]+$/) next; if (path ~ /^nginx\\/modules-enabled\\// && tgt ~ /^\\/usr\\/share\\/nginx\\/modules-available\\/[^\\/]+$/) next; if (path ~ /^nginx\\/modules-enabled\\// && tgt ~ /^\\/etc\\/nginx\\/modules-available\\/[^\\/]+$/) next; print line }' | head -n 5)`,
    'if [ -n "$BAD_LINK" ]; then echo "ARCHIVE_INVALID:unsafe_symlink:$BAD_LINK"; exit 1; fi',
    `${s}mkdir -p ${shellQuote(PROXY_BACKUP_DIR)}`,
    `ROLLBACK="${PROXY_BACKUP_DIR}/.boba-pre-restore-$$.tar.gz"`,
    'CUR=""',
    `${s}test -d /etc/nginx && CUR="$CUR nginx"`,
    `${s}test -d /etc/caddy && CUR="$CUR caddy"`,
    `if [ -n "$CUR" ]; then ${s}tar -czf "$ROLLBACK" -C /etc $CUR; fi`,
    `HAS_NGINX_IN_ARCHIVE=0; ${s}tar -tzf "$ARCHIVE" | grep -q '^nginx/' && HAS_NGINX_IN_ARCHIVE=1 || true`,
    `HAS_CADDY_IN_ARCHIVE=0; ${s}tar -tzf "$ARCHIVE" | grep -q '^caddy/' && HAS_CADDY_IN_ARCHIVE=1 || true`,
    `if ! ${s}tar -xzf "$ARCHIVE" -C /etc 2>&1; then if ${s}test -f "$ROLLBACK"; then ${s}tar -xzf "$ROLLBACK" -C /etc 2>/dev/null || true; ${s}rm -f "$ROLLBACK"; fi; echo "RESTORE_EXTRACT_FAILED"; exit 1; fi`,
    // Validate every engine present in the restored archive
    'HAS_VAL_ERR=0',
    'OUT_N=""',
    'OUT_C=""',
    'if [ "$HAS_NGINX_IN_ARCHIVE" = "1" ] && command -v nginx >/dev/null 2>&1; then',
    `  if ! OUT_N=$(${s}nginx -t 2>&1); then HAS_VAL_ERR=1; fi`,
    'fi',
    `if [ "$HAS_CADDY_IN_ARCHIVE" = "1" ] && command -v caddy >/dev/null 2>&1 && ${s}test -f ${shellQuote(CADDYFILE_PATH)}; then`,
    `  if ! OUT_C=$(${s}caddy validate --config ${shellQuote(CADDYFILE_PATH)} --adapter caddyfile 2>&1); then HAS_VAL_ERR=1; fi`,
    'fi',
    'if [ "$HAS_VAL_ERR" = "1" ]; then',
    `  if ${s}test -f "$ROLLBACK"; then ${s}tar -xzf "$ROLLBACK" -C /etc 2>/dev/null || true; ${s}rm -f "$ROLLBACK"; fi`,
    '  echo "PROXY_TEST_FAILED"',
    '  [ -n "$OUT_N" ] && printf "nginx: %s\\n" "$OUT_N"',
    '  [ -n "$OUT_C" ] && printf "caddy: %s\\n" "$OUT_C"',
    '  exit 1',
    'fi',
    `${s}rm -f "$ROLLBACK"`,
    primaryEngine === 'caddy'
      ? buildReloadServiceSnippet('caddy', s)
      : primaryEngine === 'nginx'
        ? buildReloadServiceSnippet('nginx', s)
        : 'true',
    'echo "BACKUP_RESTORED_OK"',
  ].join('\n');
}

export function buildProxyDeleteBackupCommand(filename: string, useSudo = false): string {
  if (!isValidProxyBackupFilename(filename)) {
    throw new Error(`Nama file backup tidak valid: ${filename}`);
  }
  const s = sudoPrefix(useSudo);
  return `${s}rm -f ${shellQuote(`${PROXY_BACKUP_DIR}/${filename}`)} && echo "BACKUP_DELETED_OK"`;
}
