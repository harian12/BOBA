import {
  isValidDomainName,
  isValidHttpUrl,
  isValidNginxSiteName,
  isValidRemoteAbsPath,
  shellQuote,
} from './shellSafe.ts';

// ==================== TYPES ====================

export type ProxyEngine = 'nginx' | 'caddy' | 'none';
export type ProxySiteMode = 'proxy' | 'static' | 'php' | 'redirect';
export type NginxLayout = 'debian' | 'confd';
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
  renewalTimerActive: boolean;
  phpFpmSockets: string[];
  configAccessDenied: boolean;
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
export const CADDYFILE_PATH = '/etc/caddy/Caddyfile';
export const BOBA_SITE_MARKER = '# Managed by BOBA';

const IGNORED_LISTEN_PORTS = new Set([22, 25, 53, 80, 443, 465, 587, 993, 995]);
const MAX_CERTBOT_DOMAINS = 50;

// ==================== SHARED HELPERS ====================

function sudoPrefix(useSudo: boolean): string {
  return useSudo ? 'sudo ' : '';
}

function toBase64Utf8(text: string): string {
  const bytes = new TextEncoder().encode(text);
  let binary = '';
  for (let i = 0; i < bytes.length; i++) {
    binary += String.fromCharCode(bytes[i]!);
  }
  if (typeof btoa === 'function') {
    return btoa(binary);
  }
  return Buffer.from(bytes).toString('base64');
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

export function isValidMaxBodySize(value: string): boolean {
  const v = value.trim();
  if (!v) return true;
  return /^\d{1,5}[kKmMgG]?$/.test(v);
}

export function isValidEmail(value: string): boolean {
  const v = value.trim();
  if (!v || v.length > 254 || /[\r\n\0\s'"`;|&<>(){}$\\]/.test(v)) return false;
  return /^[^\s@]+@[^\s@]+\.[^\s@]{2,}$/.test(v);
}

export function isValidProxyBackupFilename(filename: string): boolean {
  const v = filename.trim();
  if (!v || v.includes('/') || v.includes('\\') || v.includes('..')) return false;
  return /^proxy-backup-[a-zA-Z0-9._-]+\.tar\.gz$/.test(v);
}

export function isValidProxyConfigPath(targetPath: string, engine?: 'nginx' | 'caddy'): boolean {
  if (!isValidRemoteAbsPath(targetPath)) return false;
  if (targetPath.includes('//')) return false;
  const isNginx = targetPath.startsWith('/etc/nginx/');
  const isCaddy = targetPath.startsWith('/etc/caddy/');
  if (engine === 'nginx') return isNginx;
  if (engine === 'caddy') return isCaddy;
  return isNginx || isCaddy;
}

export function isValidPhpSocket(value: string): boolean {
  const raw = value.trim();
  if (!raw) return false;
  const cleaned = raw.startsWith('unix:') ? raw.slice(5) : raw;
  if (cleaned.startsWith('/')) {
    return isValidRemoteAbsPath(cleaned);
  }
  // TCP fastcgi endpoint like 127.0.0.1:9000
  const m = cleaned.match(/^([a-zA-Z0-9.\-]+):(\d{1,5})$/);
  if (!m) return false;
  const port = Number(m[2]);
  return port >= 1 && port <= 65535;
}

export function isValidCaddySiteId(value: string): boolean {
  return /^[a-z0-9][a-z0-9_-]{0,63}$/.test(value.trim());
}

export function makeCaddySiteId(domains: string[], siteName?: string): string {
  const base = (siteName || domains[0] || 'site')
    .toLowerCase()
    .replace(/^\*\./, 'wildcard-')
    .replace(/[^a-z0-9_-]+/g, '-')
    .replace(/^-+|-+$/g, '')
    .slice(0, 48);
  return base || 'site';
}

export function normalizeNginxFilename(siteName: string, layout: NginxLayout): string {
  const raw = siteName.trim().replace(/\.disabled$/, '');
  const cleaned = layout === 'confd' && !raw.endsWith('.conf') ? `${raw}.conf` : raw;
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
      const ok = isValidDomainName(d, {
        allowWildcard: draft.engine === 'caddy',
        allowLocalhost: true,
      });
      if (!ok) {
        errors.push(`Domain tidak valid: "${d}".`);
      }
    }
  }

  if (draft.engine === 'nginx') {
    if (!draft.siteName.trim()) {
      errors.push('Nama file site Nginx wajib diisi.');
    } else if (!isValidNginxSiteName(draft.siteName.trim())) {
      errors.push('Nama file site hanya boleh berisi huruf, angka, titik, underscore, atau strip (tanpa ".." atau "/").');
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
    errors.push('client_max_body_size tidak valid (contoh: 50m, 100M, 1g).');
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
    phpFpmSockets: [],
    configAccessDenied: false,
    sites: [],
    certificates: [],
    upstreamHints: [],
    rawConfigFiles: [],
    caddyfileRaw: '',
  };
}

// ==================== STATUS COLLECTOR ====================

export function buildProxyStatusCommand(useSudo = false): string {
  const s = sudoPrefix(useSudo);
  return [
    'export PATH="$PATH:/usr/sbin:/sbin:/usr/local/sbin:/usr/local/bin:/snap/bin"',
    'echo "---ENGINES---"',
    'if command -v nginx >/dev/null 2>&1; then',
    '  echo "NGINX_INSTALLED=1"',
    '  NV=$(nginx -v 2>&1 | head -n 1 | tr -d "\\r")',
    '  echo "NGINX_VERSION=$NV"',
    '  if (command -v systemctl >/dev/null 2>&1 && systemctl is-active --quiet nginx) || pgrep -x nginx >/dev/null 2>&1; then echo "NGINX_ACTIVE=1"; else echo "NGINX_ACTIVE=0"; fi',
    'else echo "NGINX_INSTALLED=0"; echo "NGINX_ACTIVE=0"; fi',
    'if [ -d /etc/nginx/sites-available ] && [ -d /etc/nginx/sites-enabled ]; then echo "NGINX_LAYOUT=debian"; else echo "NGINX_LAYOUT=confd"; fi',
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
    `  if ${s}certbot plugins 2>/dev/null | grep -qi "nginx"; then echo "CERTBOT_NGINX=1"; else echo "CERTBOT_NGINX=0"; fi`,
    'else echo "CERTBOT_INSTALLED=0"; echo "CERTBOT_NGINX=0"; fi',
    'if (command -v systemctl >/dev/null 2>&1 && (systemctl is-active --quiet certbot.timer || systemctl is-active --quiet certbot-renew.timer)) || ls /etc/cron.d/*certbot* >/dev/null 2>&1; then echo "RENEWAL_TIMER=1"; else echo "RENEWAL_TIMER=0"; fi',
    'ACCESS_DENIED=0',
    `if [ -d /etc/nginx ] && ! ${s}test -r /etc/nginx/nginx.conf 2>/dev/null; then ACCESS_DENIED=1; fi`,
    `if [ -f /etc/caddy/Caddyfile ] && ! ${s}test -r /etc/caddy/Caddyfile 2>/dev/null; then ACCESS_DENIED=1; fi`,
    'echo "ACCESS_DENIED=$ACCESS_DENIED"',
    'echo "---END_ENGINES---"',

    'echo "---NGINX_TEST---"',
    'if command -v nginx >/dev/null 2>&1; then',
    `  if OUT=$(${s}nginx -t 2>&1); then echo "RC=0"; else echo "RC=1"; fi`,
    '  printf "%s\\n" "$OUT"',
    'fi',
    'echo "---END_NGINX_TEST---"',

    'echo "---NGINX_ENABLED_LIST---"',
    `if [ -d /etc/nginx/sites-enabled ]; then ${s}ls -1 /etc/nginx/sites-enabled 2>/dev/null || true; fi`,
    'echo "---END_NGINX_ENABLED_LIST---"',

    'echo "---NGINX_SITES_AVAILABLE---"',
    'COUNT=0',
    'if [ -d /etc/nginx/sites-available ]; then',
    `  for f in $(${s}find /etc/nginx/sites-available -maxdepth 1 \\( -type f -o -type l \\) 2>/dev/null | sort); do`,
    '    [ "$COUNT" -ge 50 ] && break',
    '    BASE=$(basename "$f")',
    '    case "$BASE" in *.boba-bak|*.boba-tmp|.*) continue ;; esac',
    `    SIZE=$(${s}wc -c < "$f" 2>/dev/null || echo 0)`,
    '    [ "$SIZE" -gt 65536 ] 2>/dev/null && continue',
    '    COUNT=$((COUNT+1))',
    '    echo "<<<FILE:$f>>>"',
    `    ${s}cat "$f" 2>/dev/null || true`,
    '    echo ""',
    '    echo "<<<END_FILE>>>"',
    '  done',
    'fi',
    'echo "---END_NGINX_SITES_AVAILABLE---"',

    'echo "---NGINX_CONFD---"',
    'COUNT=0',
    'if [ -d /etc/nginx/conf.d ]; then',
    `  for f in $(${s}find /etc/nginx/conf.d -maxdepth 1 -type f \\( -name "*.conf" -o -name "*.conf.disabled" \\) 2>/dev/null | sort); do`,
    '    [ "$COUNT" -ge 50 ] && break',
    `    SIZE=$(${s}wc -c < "$f" 2>/dev/null || echo 0)`,
    '    [ "$SIZE" -gt 65536 ] 2>/dev/null && continue',
    '    COUNT=$((COUNT+1))',
    '    echo "<<<FILE:$f>>>"',
    `    ${s}cat "$f" 2>/dev/null || true`,
    '    echo ""',
    '    echo "<<<END_FILE>>>"',
    '  done',
    'fi',
    'echo "---END_NGINX_CONFD---"',

    'echo "---CADDY_TEST---"',
    'if command -v caddy >/dev/null 2>&1 && [ -f /etc/caddy/Caddyfile ]; then',
    `  if OUT=$(${s}caddy validate --config /etc/caddy/Caddyfile --adapter caddyfile 2>&1); then echo "RC=0"; else echo "RC=1"; fi`,
    '  printf "%s\\n" "$OUT"',
    'fi',
    'echo "---END_CADDY_TEST---"',

    'echo "---CADDY_FILE---"',
    `if [ -f /etc/caddy/Caddyfile ]; then ${s}cat /etc/caddy/Caddyfile 2>/dev/null || true; fi`,
    'echo ""',
    'echo "---END_CADDY_FILE---"',

    'echo "---CERTBOT---"',
    `if command -v certbot >/dev/null 2>&1; then ${s}certbot certificates 2>&1 || true; fi`,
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
    '[ -f /etc/nginx/nginx.conf ] && echo "/etc/nginx/nginx.conf"',
    `if [ -d /etc/nginx/sites-available ]; then ${s}find /etc/nginx/sites-available -maxdepth 1 -type f 2>/dev/null | grep -v '\\.boba-' | sort; fi`,
    `if [ -d /etc/nginx/conf.d ]; then ${s}find /etc/nginx/conf.d -maxdepth 1 -type f \\( -name "*.conf" -o -name "*.conf.disabled" \\) 2>/dev/null | sort; fi`,
    '[ -f /etc/caddy/Caddyfile ] && echo "/etc/caddy/Caddyfile"',
    'echo "---END_RAW_FILES---"',
  ].join('\n');
}

// ==================== PARSERS ====================

function splitTopLevelBlocks(content: string): Array<{ header: string; body: string; raw: string; prefixComment: string }> {
  const blocks: Array<{ header: string; body: string; raw: string; prefixComment: string }> = [];
  const lines = content.split(/\r?\n/);

  let depth = 0;
  let inSingleQuote = false;
  let inDoubleQuote = false;
  let currentHeader: string[] = [];
  let pendingComments: string[] = [];
  let blockStartLine = -1;
  let bodyLines: string[] = [];
  let rawLines: string[] = [];

  for (let i = 0; i < lines.length; i++) {
    const line = lines[i]!;
    const trimmed = line.trim();

    if (depth === 0) {
      if (!trimmed) {
        if (currentHeader.length === 0) pendingComments = [];
        continue;
      }
      if (trimmed.startsWith('#')) {
        if (currentHeader.length === 0) pendingComments.push(trimmed);
        continue;
      }
    }

    let openedThisLine = false;
    let closedThisLine = false;
    let inComment = false;

    for (let c = 0; c < line.length; c++) {
      const ch = line[c]!;
      const prev = c > 0 ? line[c - 1] : '';
      if (!inSingleQuote && !inDoubleQuote && ch === '#') {
        inComment = true;
        break;
      }
      if (!inComment && ch === "'" && !inDoubleQuote && prev !== '\\') {
        inSingleQuote = !inSingleQuote;
      } else if (!inComment && ch === '"' && !inSingleQuote && prev !== '\\') {
        inDoubleQuote = !inDoubleQuote;
      } else if (!inSingleQuote && !inDoubleQuote) {
        if (ch === '{') {
          if (depth === 0) {
            const beforeBrace = line.slice(0, c).trim();
            if (beforeBrace) currentHeader.push(beforeBrace);
            blockStartLine = i;
            rawLines = [line];
            bodyLines = [];
            openedThisLine = true;
          }
          depth++;
        } else if (ch === '}') {
          if (depth > 0) {
            depth--;
            if (depth === 0) {
              closedThisLine = true;
              if (!openedThisLine) rawLines.push(line);
              blocks.push({
                header: currentHeader.join(' ').trim(),
                body: bodyLines.join('\n').trim(),
                raw: rawLines.join('\n'),
                prefixComment: pendingComments.join('\n'),
              });
              currentHeader = [];
              pendingComments = [];
              bodyLines = [];
              rawLines = [];
              blockStartLine = -1;
            }
          }
        }
      }
    }

    if (depth === 0 && !closedThisLine && trimmed && !trimmed.startsWith('#')) {
      currentHeader.push(trimmed);
    } else if (depth > 0 && !openedThisLine && i > blockStartLine) {
      rawLines.push(line);
      bodyLines.push(line);
    } else if (openedThisLine && closedThisLine) {
      // single-line block `{ ... }` handled above
      const openIdx = line.indexOf('{');
      const closeIdx = line.lastIndexOf('}');
      const last = blocks[blocks.length - 1];
      if (last && openIdx !== -1 && closeIdx > openIdx) {
        last.body = line.slice(openIdx + 1, closeIdx).trim();
      }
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

  const targetBlocks = serverBlocks.length > 0 ? serverBlocks : [{ header: 'server', body: content, raw: content, prefixComment: '' }];

  for (const block of targetBlocks) {
    // server_name directive(s)
    const snRegex = /^\s*server_name\s+([^;]+);/gm;
    let m: RegExpExecArray | null;
    while ((m = snRegex.exec(block.body)) !== null) {
      const tokens = m[1]!.trim().split(/\s+/);
      for (const tok of tokens) {
        const cleaned = tok.trim();
        if (cleaned && cleaned !== '_') domainSet.add(cleaned);
      }
    }

    if (/^\s*listen\s+[^;]*\b443\b[^;]*\bssl\b/im.test(block.body) || /^\s*ssl_certificate\s+/m.test(block.body)) {
      sslEnabled = true;
    }

    const certMatch = block.body.match(/^\s*ssl_certificate\s+([^;\s]+);/m);
    if (certMatch && !sslCertPath) sslCertPath = certMatch[1];

    const keyMatch = block.body.match(/^\s*ssl_certificate_key\s+([^;\s]+);/m);
    if (keyMatch && !sslKeyPath) sslKeyPath = keyMatch[1];

    const proxyMatch = block.body.match(/^\s*proxy_pass\s+([^;\s]+);/m);
    if (proxyMatch && !upstreamUrl) upstreamUrl = proxyMatch[1];

    const rootMatch = block.body.match(/^\s*root\s+([^;\s]+);/m);
    if (rootMatch && !rootPath) rootPath = rootMatch[1];

    const fcgiMatch = block.body.match(/^\s*fastcgi_pass\s+([^;\s]+);/m);
    if (fcgiMatch && !phpSocket) phpSocket = fcgiMatch[1];

    const bodySizeMatch = block.body.match(/^\s*client_max_body_size\s+([^;\s]+);/m);
    if (bodySizeMatch && !clientMaxBodySize) clientMaxBodySize = bodySizeMatch[1];

    const redirMatch = block.body.match(/^\s*return\s+(301|302)\s+([^;\s]+);/m);
    if (redirMatch) {
      const target = redirMatch[2]!;
      if (target.includes('https://$host') || target.includes('https://$server_name')) {
        forceHttps = true;
      } else if (!redirectTarget) {
        redirectCode = Number(redirMatch[1]) as 301 | 302;
        redirectTarget = target;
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
    rawContent: content,
  };
}

export function parseCaddyBlocks(content: string): ReverseProxySite[] {
  const sites: ReverseProxySite[] = [];
  if (!content || !content.trim()) return sites;

  const blocks = splitTopLevelBlocks(content);
  for (let idx = 0; idx < blocks.length; idx++) {
    const b = blocks[idx]!;
    const header = b.header.trim();
    // Skip global options `{ ... }`, snippet definitions `(name) { ... }`, and http matcher blocks
    if (!header || header.startsWith('(') || header.startsWith('@')) continue;

    const rawTokens = header
      .split(/[\s,]+/)
      .map((t) => t.trim())
      .filter(Boolean);
    if (rawTokens.length === 0) continue;

    const domains = rawTokens.map((t) => t.replace(/^https?:\/\//i, '').replace(/\/.*$/, '')).filter(Boolean);
    const hasHttpOnly = rawTokens.every((t) => /^http:\/\//i.test(t));

    const markerMatch = b.prefixComment.match(/#\s*BEGIN BOBA SITE\s+([a-z0-9][a-z0-9_-]{0,63})/i);
    const siteId = markerMatch ? markerMatch[1]! : makeCaddySiteId(domains, `caddy-${idx + 1}`);
    const isManagedByBoba = Boolean(markerMatch) || b.prefixComment.includes(BOBA_SITE_MARKER);

    const proxyMatch = b.body.match(/^\s*reverse_proxy\s+(?:[^\s]+\s+)?(https?:\/\/[^\s{]+|[^\s{]+:\d{1,5})/m);
    const rootMatch = b.body.match(/^\s*root\s+(?:\*\s+)?([^\s{]+)/m);
    const phpMatch = b.body.match(/^\s*php_fastcgi\s+([^\s{]+)/m);
    const redirMatch = b.body.match(/^\s*redir\s+([^\s{]+)(?:\s+(301|302|permanent|temporary))?/m);
    const bodySizeMatch = b.body.match(/max_size\s+([0-9]+[kKmMgG][bB]?)/m);

    let upstreamUrl = proxyMatch ? proxyMatch[1] : undefined;
    if (upstreamUrl && !/^https?:\/\//i.test(upstreamUrl)) {
      upstreamUrl = `http://${upstreamUrl}`;
    }
    const rootPath = rootMatch ? rootMatch[1] : undefined;
    const phpSocket = phpMatch ? phpMatch[1] : undefined;
    const redirectTarget = redirMatch ? redirMatch[1] : undefined;
    const redirectCode: 301 | 302 | undefined = redirMatch
      ? redirMatch[2] === '302' || redirMatch[2] === 'temporary'
        ? 302
        : 301
      : undefined;

    let mode: ProxySiteMode = 'static';
    if (upstreamUrl) mode = 'proxy';
    else if (phpSocket) mode = 'php';
    else if (redirectTarget && !rootPath) mode = 'redirect';

    const sslEnabled = !hasHttpOnly && domains.some((d) => d !== 'localhost' && !d.startsWith(':'));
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
      websocketSupport: mode === 'proxy', // Caddy handles WebSocket upgrades automatically
      clientMaxBodySize: bodySizeMatch ? bodySizeMatch[1]!.replace(/[bB]$/, '') : undefined,
      forceHttps: sslEnabled,
      gzipEnabled,
      securityHeaders,
      isManagedByBoba,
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
      const parsed = Date.parse(expiryDate.replace(' ', 'T'));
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
  const seen = new Set<number>();
  const hints: ReverseProxyUpstreamHint[] = [];

  for (const line of portsOutput.split(/\r?\n/)) {
    if (!/LISTEN/i.test(line)) continue;
    const addrMatch = line.match(/(?:127\.0\.0\.1|0\.0\.0\.0|\[::\]|\[::1\]|\*|::):(\d{1,5})\b/);
    if (!addrMatch) continue;
    const port = Number(addrMatch[1]);
    if (!Number.isInteger(port) || port < 1 || port > 65535) continue;
    if (IGNORED_LISTEN_PORTS.has(port) || seen.has(port)) continue;
    seen.add(port);

    const procMatch = line.match(/users:\(\("([^"]+)"/);
    const procName = procMatch ? procMatch[1] : 'app';
    hints.push({
      label: `${procName} (:${port})`,
      port,
      source: 'listening',
      address: `http://127.0.0.1:${port}`,
    });
  }

  return hints.sort((a, b) => a.port - b.port);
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
  status.nginxLayout = kv.get('NGINX_LAYOUT') === 'debian' ? 'debian' : 'confd';
  status.caddyInstalled = kv.get('CADDY_INSTALLED') === '1';
  status.caddyVersion = kv.get('CADDY_VERSION') || '';
  status.caddyActive = kv.get('CADDY_ACTIVE') === '1';
  status.apacheActive = kv.get('APACHE_ACTIVE') === '1';
  status.certbotInstalled = kv.get('CERTBOT_INSTALLED') === '1';
  status.certbotVersion = kv.get('CERTBOT_VERSION') || '';
  status.certbotNginxPlugin = kv.get('CERTBOT_NGINX') === '1';
  status.renewalTimerActive = kv.get('RENEWAL_TIMER') === '1';
  status.configAccessDenied = kv.get('ACCESS_DENIED') === '1';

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

  const confdFiles = parseDelimitedFiles(extractSection(raw, 'NGINX_CONFD'));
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
  status.certificates = parseCertbotCertificates(extractSection(raw, 'CERTBOT'), nowMs);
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

export function generateNginxServerBlock(draft: ReverseProxySiteDraft): string {
  const errors = validateSiteDraft({ ...draft, engine: 'nginx' });
  if (errors.length > 0) {
    throw new Error(errors.join(' '));
  }

  const domains = draft.domains.map((d) => d.trim().toLowerCase()).join(' ');
  const lines: string[] = [
    BOBA_SITE_MARKER,
    'server {',
    '    listen 80;',
    '    listen [::]:80;',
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
    lines.push(
      '',
      '    location / {',
      `        proxy_pass ${upstream};`,
      '        proxy_http_version 1.1;',
      '        proxy_set_header Host $host;',
      '        proxy_set_header X-Real-IP $remote_addr;',
      '        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;',
      '        proxy_set_header X-Forwarded-Proto $scheme;',
    );
    if (draft.websocketSupport) {
      lines.push(
        '        proxy_set_header Upgrade $http_upgrade;',
        '        proxy_set_header Connection "upgrade";',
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
      '    location ~ /\\. {',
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
    lines.push(`    redir ${draft.redirectTarget.trim()}{uri} ${kind}`);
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
  const markerRe = new RegExp(
    `#\\s*BEGIN BOBA SITE\\s+${escapedId}[\\s\\S]*?#\\s*END BOBA SITE\\s+${escapedId}`,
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
    `\\n?#\\s*BEGIN BOBA SITE\\s+${escapedId}[\\s\\S]*?#\\s*END BOBA SITE\\s+${escapedId}\\n?`,
  );
  if (!markerRe.test(normalized)) {
    throw new Error(`Blok site "${siteId}" tidak ditemukan dengan marker BOBA. Gunakan editor Raw Config.`);
  }
  return `${normalized.replace(markerRe, '\n\n').replace(/\n{3,}/g, '\n\n').trim()}\n`;
}

// ==================== ATOMIC COMMAND BUILDERS ====================

function buildValidateAndReloadSnippet(engine: 'nginx' | 'caddy', s: string): string {
  if (engine === 'nginx') {
    return `${s}nginx -t 2>&1`;
  }
  return `${s}caddy validate --config ${shellQuote(CADDYFILE_PATH)} --adapter caddyfile 2>&1`;
}

function buildReloadServiceSnippet(engine: 'nginx' | 'caddy', s: string): string {
  if (engine === 'nginx') {
    return `(${s}systemctl reload nginx 2>&1 || ${s}service nginx reload 2>&1 || ${s}rc-service nginx reload 2>&1 || ${s}nginx -s reload 2>&1 || true)`;
  }
  return `(${s}systemctl reload caddy 2>&1 || ${s}service caddy reload 2>&1 || ${s}caddy reload --config ${shellQuote(CADDYFILE_PATH)} 2>&1 || true)`;
}

export function buildUpsertNginxSiteCommand(
  draft: ReverseProxySiteDraft,
  layout: NginxLayout,
  useSudo = false,
): string {
  const s = sudoPrefix(useSudo);
  const content = generateNginxServerBlock(draft);
  const filename = normalizeNginxFilename(draft.siteName, layout);
  const targetDir = layout === 'debian' ? NGINX_SITES_AVAILABLE : NGINX_CONF_D;
  const targetPath = `${targetDir}/${filename}`;
  const enabledLink = `${NGINX_SITES_ENABLED}/${filename}`;
  const bakPath = `${targetPath}.boba-bak`;
  const tmpPath = `${targetPath}.boba-tmp`;
  const b64 = toBase64Utf8(content);

  const lines: string[] = [
    'set -e',
    `${s}mkdir -p ${shellQuote(targetDir)} ${shellQuote(PROXY_BACKUP_DIR)}`,
    'HAD_OLD=0',
    `if ${s}test -f ${shellQuote(targetPath)}; then HAD_OLD=1; ${s}cp -a ${shellQuote(targetPath)} ${shellQuote(bakPath)}; fi`,
    `if ! printf '%s' ${shellQuote(b64)} | base64 -d | ${s}tee ${shellQuote(tmpPath)} >/dev/null; then ${s}rm -f ${shellQuote(tmpPath)} ${shellQuote(bakPath)}; echo "PROXY_WRITE_FAILED"; exit 1; fi`,
    `if ! ${s}chmod 644 ${shellQuote(tmpPath)} || ! ${s}mv ${shellQuote(tmpPath)} ${shellQuote(targetPath)}; then ${s}rm -f ${shellQuote(tmpPath)} ${shellQuote(bakPath)}; echo "PROXY_WRITE_FAILED"; exit 1; fi`,
  ];

  if (layout === 'debian' && draft.enableImmediately) {
    lines.push(
      'HAD_LINK=0',
      `if ${s}test -L ${shellQuote(enabledLink)} || ${s}test -e ${shellQuote(enabledLink)}; then HAD_LINK=1; fi`,
      `${s}mkdir -p ${shellQuote(NGINX_SITES_ENABLED)}`,
      `${s}ln -sf ${shellQuote(targetPath)} ${shellQuote(enabledLink)}`,
    );
  }

  const rollbackLink = layout === 'debian' && draft.enableImmediately
    ? `if [ "$HAD_LINK" = "0" ]; then ${s}rm -f ${shellQuote(enabledLink)}; fi; `
    : '';

  lines.push(
    `if ! TEST_OUT=$(${buildValidateAndReloadSnippet('nginx', s)}); then echo "PROXY_TEST_FAILED"; echo "$TEST_OUT"; ${rollbackLink}if [ "$HAD_OLD" = "1" ]; then ${s}mv ${shellQuote(bakPath)} ${shellQuote(targetPath)}; else ${s}rm -f ${shellQuote(targetPath)}; fi; exit 1; fi`,
    `${s}rm -f ${shellQuote(bakPath)}`,
    buildReloadServiceSnippet('nginx', s),
    'echo "PROXY_SAVED_OK"',
  );

  return lines.join('\n');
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

  // conf.d layout: rename .conf <-> .conf.disabled
  const enabledPath = `${NGINX_CONF_D}/${base.endsWith('.conf') ? base : `${base}.conf`}`;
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
  const s = sudoPrefix(useSudo);
  const b64 = toBase64Utf8(content);
  const bakPath = `${targetPath}.boba-bak`;
  const tmpPath = `${targetPath}.boba-tmp`;
  const dirPath = targetPath.slice(0, targetPath.lastIndexOf('/'));

  return [
    'set -e',
    `${s}mkdir -p ${shellQuote(dirPath)}`,
    'HAD_OLD=0',
    `if ${s}test -f ${shellQuote(targetPath)}; then HAD_OLD=1; ${s}cp -a ${shellQuote(targetPath)} ${shellQuote(bakPath)}; fi`,
    `if ! printf '%s' ${shellQuote(b64)} | base64 -d | ${s}tee ${shellQuote(tmpPath)} >/dev/null; then ${s}rm -f ${shellQuote(tmpPath)} ${shellQuote(bakPath)}; echo "PROXY_WRITE_FAILED"; exit 1; fi`,
    `if ! ${s}chmod 644 ${shellQuote(tmpPath)} || ! ${s}mv ${shellQuote(tmpPath)} ${shellQuote(targetPath)}; then ${s}rm -f ${shellQuote(tmpPath)} ${shellQuote(bakPath)}; echo "PROXY_WRITE_FAILED"; exit 1; fi`,
    `if ! TEST_OUT=$(${buildValidateAndReloadSnippet(engine, s)}); then echo "PROXY_TEST_FAILED"; echo "$TEST_OUT"; if [ "$HAD_OLD" = "1" ]; then ${s}mv ${shellQuote(bakPath)} ${shellQuote(targetPath)}; else ${s}rm -f ${shellQuote(targetPath)}; fi; exit 1; fi`,
    `${s}rm -f ${shellQuote(bakPath)}`,
    buildReloadServiceSnippet(engine, s),
    'echo "PROXY_SAVED_OK"',
  ].join('\n');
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
    `(${s}systemctl enable --now ${engine} 2>&1 || ${s}service ${engine} start 2>&1 || ${s}rc-service ${engine} start 2>&1 || true)`,
    'echo "PROXY_INSTALL_OK"',
  ];
  return lines.join('\n');
}

export function buildProxyServiceCommand(
  engine: 'nginx' | 'caddy',
  action: ProxyServiceAction,
  useSudo = false,
): string {
  const s = sudoPrefix(useSudo);
  if (action === 'test') {
    return [
      `if OUT=$(${buildValidateAndReloadSnippet(engine, s)}); then`,
      '  echo "$OUT"',
      '  echo "PROXY_TEST_OK"',
      'else',
      '  echo "$OUT"',
      '  echo "PROXY_TEST_FAILED"',
      '  exit 1',
      'fi',
    ].join('\n');
  }
  const fallback = engine === 'nginx' && action === 'reload' ? ` || ${s}nginx -s reload 2>&1` : '';
  return [
    `if ${s}systemctl ${action} ${engine} 2>&1 || ${s}service ${engine} ${action} 2>&1 || ${s}rc-service ${engine} ${action} 2>&1${fallback}; then`,
    '  echo "PROXY_SERVICE_OK"',
    'else',
    '  echo "PROXY_SERVICE_FAILED"',
    '  exit 1',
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
  if (!isValidEmail(opts.email)) {
    throw new Error('Alamat email Let\'s Encrypt tidak valid.');
  }
  if (opts.method === 'webroot' && (!opts.webrootPath || !isValidRemoteAbsPath(opts.webrootPath))) {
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
    `if [ -d ${shellQuote(PROXY_BACKUP_DIR)} ]; then`,
    `  ${s}ls -lh ${shellQuote(PROXY_BACKUP_DIR)}/proxy-backup-*.tar.gz 2>/dev/null || true`,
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
    'TARGETS=""',
    '[ -d /etc/nginx ] && TARGETS="$TARGETS nginx"',
    '[ -d /etc/caddy ] && TARGETS="$TARGETS caddy"',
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
  const validateCmd =
    primaryEngine === 'caddy'
      ? `${s}caddy validate --config ${shellQuote(CADDYFILE_PATH)} --adapter caddyfile 2>&1`
      : primaryEngine === 'nginx'
        ? `${s}nginx -t 2>&1`
        : 'true';

  return [
    'set -e',
    `ARCHIVE=${shellQuote(fullPath)}`,
    `if ! ${s}test -f "$ARCHIVE"; then echo "BACKUP_NOT_FOUND"; exit 1; fi`,
    `if ! ${s}tar -tzf "$ARCHIVE" >/dev/null 2>&1; then echo "ARCHIVE_INVALID:corrupt_tar"; exit 1; fi`,
    `BAD=$(${s}tar -tzf "$ARCHIVE" | awk '{gsub(/^\\.\\//,""); if ($0 != "" && ($0 ~ /^\\// || $0 ~ /\\.\\./ || $0 ~ /\\\\/ || $0 !~ /^(nginx|caddy)(\\/|$)/)) print $0}' | head -n 5)`,
    'if [ -n "$BAD" ]; then echo "ARCHIVE_INVALID:$BAD"; exit 1; fi',
    `if ${s}tar -tvzf "$ARCHIVE" | grep -Eq '^[lhcbps]'; then echo "ARCHIVE_INVALID:forbidden_entry_type"; exit 1; fi`,
    `${s}mkdir -p ${shellQuote(PROXY_BACKUP_DIR)}`,
    `ROLLBACK="${PROXY_BACKUP_DIR}/.boba-pre-restore-$$.tar.gz"`,
    'CUR=""',
    '[ -d /etc/nginx ] && CUR="$CUR nginx"',
    '[ -d /etc/caddy ] && CUR="$CUR caddy"',
    `if [ -n "$CUR" ]; then ${s}tar -czf "$ROLLBACK" -C /etc $CUR; fi`,
    `if ! ${s}tar -xzf "$ARCHIVE" -C /etc 2>&1; then if [ -f "$ROLLBACK" ]; then ${s}tar -xzf "$ROLLBACK" -C /etc 2>/dev/null || true; ${s}rm -f "$ROLLBACK"; fi; echo "RESTORE_EXTRACT_FAILED"; exit 1; fi`,
    `if ! TEST_OUT=$(${validateCmd}); then if [ -f "$ROLLBACK" ]; then ${s}tar -xzf "$ROLLBACK" -C /etc 2>/dev/null || true; ${s}rm -f "$ROLLBACK"; fi; echo "PROXY_TEST_FAILED"; echo "$TEST_OUT"; exit 1; fi`,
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
