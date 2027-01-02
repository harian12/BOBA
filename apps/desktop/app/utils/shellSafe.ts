/**
 * POSIX-safe shell quoting and strict input validators for remote SSH/SFTP commands.
 */

export function shellQuote(value: string): string {
  return `'${String(value ?? '').replace(/'/g, "'\\''")}'`;
}

/**
 * Quotes a remote filesystem path while allowing a leading `~` or `~/` to expand via `$HOME`.
 */
export function shellQuotePath(path: string): string {
  const raw = (path ?? '').trim();
  if (!raw || raw === '.' || raw === '~') return '"$HOME"';
  if (raw.startsWith('~/')) {
    return `"$HOME/"${shellQuote(raw.slice(2))}`;
  }
  return shellQuote(raw);
}

/**
 * Strict IPv6 address validator (accepts compressed `::`, rejects `:::`, >8 groups, >4 hex digits per group).
 */
export function isValidIpv6Address(value: string): boolean {
  const v = value.trim();
  if (!v || v.length > 45 || !/^[0-9a-fA-F:]+$/.test(v) || !v.includes(':')) return false;
  if (v.includes(':::')) return false;
  const halves = v.split('::');
  if (halves.length > 2) return false;
  const parseGroups = (part: string): string[] | null => {
    if (!part) return [];
    const groups = part.split(':');
    if (groups.some((g) => !/^[0-9a-fA-F]{1,4}$/.test(g))) return null;
    return groups;
  };
  const left = parseGroups(halves[0] ?? '');
  if (!left) return false;
  if (halves.length === 1) {
    return left.length === 8;
  }
  const right = parseGroups(halves[1] ?? '');
  if (!right) return false;
  return left.length + right.length < 8;
}

/**
 * Validates hostname, IPv4, or IPv6 (with or without brackets). Rejects leading `-` and shell metacharacters.
 */
export function isValidHostOrIp(value: string): boolean {
  const v = value.trim();
  if (!v || v.length > 253 || v.startsWith('-')) return false;
  if (/[\s'"`;|&<>(){}$\\!\r\n]/.test(v)) return false;
  const unbracketed = v.startsWith('[') && v.endsWith(']') ? v.slice(1, -1) : v;
  if (!unbracketed) return false;
  if (unbracketed.includes(':')) {
    return isValidIpv6Address(unbracketed);
  }
  return /^[a-zA-Z0-9]([a-zA-Z0-9._-]*[a-zA-Z0-9])?$/.test(unbracketed);
}

/**
 * Splits `host:port` safely including bracketed IPv6 `[::1]:443`.
 */
export function splitHostPort(input: string, defaultPort = '443'): { host: string; port: string } | null {
  const trimmed = input.trim().replace(/^https?:\/\//i, '').split('/')[0]?.trim() || '';
  if (!trimmed) return null;

  let host = '';
  let port = defaultPort;

  if (trimmed.startsWith('[')) {
    const closeIdx = trimmed.indexOf(']');
    if (closeIdx === -1) return null;
    host = trimmed.slice(1, closeIdx);
    const rest = trimmed.slice(closeIdx + 1);
    if (rest.startsWith(':')) {
      port = rest.slice(1);
    } else if (rest) {
      return null;
    }
  } else {
    const firstColon = trimmed.indexOf(':');
    const lastColon = trimmed.lastIndexOf(':');
    if (firstColon !== -1 && firstColon === lastColon) {
      host = trimmed.slice(0, lastColon);
      port = trimmed.slice(lastColon + 1) || defaultPort;
    } else {
      host = trimmed;
    }
  }

  if (!isValidHostOrIp(host)) return null;
  if (!/^\d{1,5}$/.test(port)) return null;
  const portNum = parseInt(port, 10);
  if (portNum < 1 || portNum > 65535) return null;
  return { host, port: String(portNum) };
}

export function isValidStrictCidrOrIp(value: string): boolean {
  const v = value.trim();
  if (!v || v.startsWith('-')) return false;
  if (/[\s'"`;|&<>(){}$\\!\r\n]/.test(v)) return false;

  const [addr, prefix] = v.split('/');
  if (!addr || v.split('/').length > 2) return false;

  const isIpv4 = /^(\d{1,3}\.){3}\d{1,3}$/.test(addr) && addr.split('.').every((o) => {
    const n = Number(o);
    return n >= 0 && n <= 255;
  });
  const isIpv6 = isValidIpv6Address(addr);

  if (!isIpv4 && !isIpv6) return false;
  if (prefix !== undefined) {
    if (!/^\d{1,3}$/.test(prefix)) return false;
    const p = Number(prefix);
    return isIpv4 ? p >= 0 && p <= 32 : p >= 0 && p <= 128;
  }
  return true;
}

export function isValidCidrOrIp(value: string): boolean {
  if (value.trim().toLowerCase() === 'any') return true;
  return isValidStrictCidrOrIp(value);
}

export function isValidUfwPortSpec(value: string): boolean {
  const v = value.trim();
  if (!v || v.startsWith('-')) return false;
  const m = v.match(/^(\d{1,5})(?::(\d{1,5}))?(?:\/(tcp|udp))?$/i);
  if (!m) return false;
  const start = Number(m[1]);
  if (start < 1 || start > 65535) return false;
  if (m[2] !== undefined) {
    const end = Number(m[2]);
    if (end < start || end > 65535) return false;
  }
  return true;
}

export function isValidUfwAction(value: string): value is 'allow' | 'deny' | 'reject' | 'limit' {
  return ['allow', 'deny', 'reject', 'limit'].includes(value.trim().toLowerCase());
}

export function isValidUfwProto(value: string): value is '' | 'tcp' | 'udp' {
  return ['', 'tcp', 'udp'].includes(value.trim().toLowerCase());
}

export function isValidHttpUrl(value: string): boolean {
  const v = value.trim();
  if (!v || /[\r\n\0]/.test(v)) return false;
  try {
    const u = new URL(v);
    return u.protocol === 'http:' || u.protocol === 'https:';
  } catch {
    return false;
  }
}

const VALID_DNS_TYPES = new Set([
  'A', 'AAAA', 'CNAME', 'MX', 'NS', 'TXT', 'SOA', 'PTR', 'SRV', 'CAA', 'ANY', 'NAPTR',
]);

export function isValidDnsType(value: string): boolean {
  return VALID_DNS_TYPES.has(value.trim().toUpperCase());
}

export function isValidDockerRef(value: string): boolean {
  if (!value || value !== value.trim() || /[\r\n\0]/.test(value)) return false;
  if (value.startsWith('-') || value.length > 512) return false;
  return /^[a-zA-Z0-9][a-zA-Z0-9_.\-/:@]*$/.test(value);
}

export function isValidWgPublicKey(value: string): boolean {
  const v = value.trim();
  return /^[A-Za-z0-9+/]{42,43}={0,2}$/.test(v) && v.length === 44;
}

export function isValidWgInterfaceName(value: string): boolean {
  const v = value.trim();
  return /^[a-zA-Z0-9][a-zA-Z0-9_\-]{0,14}$/.test(v);
}

export function isValidWgCidr(value: string): boolean {
  const parts = value.split(',').map((s) => s.trim()).filter(Boolean);
  if (parts.length === 0) return false;
  return parts.every((p) => isValidCidrOrIp(p) && p.includes('/'));
}

export function isValidPeerName(value: string): boolean {
  const v = value.trim();
  return /^[a-zA-Z0-9][a-zA-Z0-9_.\-]{0,63}$/.test(v);
}

export function isValidPortNumber(value: number | string): boolean {
  const n = typeof value === 'string' ? Number(value) : value;
  return Number.isInteger(n) && n >= 1 && n <= 65535;
}

export function isValidOctalMode(value: string): boolean {
  const v = value.trim();
  return /^[0-7]{3,4}$/.test(v);
}

export function isValidArchiveName(value: string): boolean {
  const v = value.trim();
  if (!v || v.startsWith('-') || v === '.' || v === '..') return false;
  if (v.includes('/') || v.includes('\\') || v.includes('..') || /[\r\n\0]/.test(v)) return false;
  return true;
}

export function isValidLinuxUsername(value: string): boolean {
  const v = value.trim();
  return /^[a-zA-Z_][a-zA-Z0-9_.\-]{0,31}\$?$/.test(v);
}

export function isValidSystemdUnitSafe(value: string): boolean {
  const v = value.trim();
  if (!v || v.startsWith('-') || v.includes('\\') || v.length > 256) return false;
  return /^[a-zA-Z0-9_@.\-:]+$/.test(v);
}

/**
 * Validates a domain name (FQDN). Optionally allows leading wildcard (`*.example.com`)
 * or single-label `localhost`. Rejects shell metacharacters, leading dashes, `..`,
 * leading/trailing whitespace, and all-numeric TLDs (e.g. `999.999.999.999`).
 */
export function isValidDomainName(
  value: string,
  options?: { allowWildcard?: boolean; allowLocalhost?: boolean },
): boolean {
  if (!value || value !== value.trim() || /[\r\n\0]/.test(value)) return false;
  const v = value.toLowerCase();
  if (v.length > 253 || v.startsWith('-') || v.endsWith('.')) return false;
  if (/[\s'"`;|&<>(){}$\\!/]/.test(v) || v.includes('..')) return false;

  if (options?.allowLocalhost && v === 'localhost') return true;

  let target = v;
  if (v.startsWith('*.')) {
    if (!options?.allowWildcard) return false;
    target = v.slice(2);
    if (!target.includes('.')) return false;
  } else if (v.includes('*')) {
    return false;
  }

  const labels = target.split('.');
  if (labels.length < 2) return false;
  const tld = labels[labels.length - 1]!;
  if (/^\d+$/.test(tld)) return false;
  return labels.every(
    (label) => label.length >= 1 && label.length <= 63 && /^[a-z0-9]([a-z0-9-]*[a-z0-9])?$/.test(label),
  );
}

/**
 * Validates a basename for Nginx site config files (`sites-available` / `conf.d` / `http.d`).
 */
export function isValidNginxSiteName(value: string): boolean {
  if (!value || value !== value.trim() || /[\r\n\0]/.test(value)) return false;
  if (value.length > 128 || value.startsWith('-') || value.startsWith('.')) return false;
  if (value.includes('..') || value.includes('/') || value.includes('\\')) return false;
  if (/\.(boba-bak|boba-tmp|boba\.bak|boba\.tmp)$/i.test(value)) return false;
  return /^[a-zA-Z0-9][a-zA-Z0-9._-]{0,127}$/.test(value);
}

/**
 * Validates an absolute POSIX path without `..`, `.`, empty `//`, whitespace, or shell metacharacters.
 */
export function isValidRemoteAbsPath(value: string): boolean {
  if (!value || value !== value.trim() || value.length > 512 || !value.startsWith('/')) return false;
  if (/[\r\n\0\s'"`;|&<>(){}$\\]/.test(value)) return false;
  if (value.includes('//')) return false;
  const segments = value.split('/');
  if (segments.some((s) => s === '..' || s === '.')) return false;
  return /^\/[a-zA-Z0-9._\/@:+=-]*$/.test(value);
}

/**
 * Validates a Docker Compose project name (lowercase alphanumeric, `-`, `_`, max 63 chars).
 */
export function isValidComposeProjectName(value: string): boolean {
  if (!value || value !== value.trim() || /[\r\n\0]/.test(value)) return false;
  return /^[a-z0-9][a-z0-9_-]{0,62}$/.test(value);
}

/**
 * Encodes UTF-8 text to base64 identically in browser WebView2 and Node.js.
 */
export function encodeUtf8Base64(text: string): string {
  const bytes = new TextEncoder().encode(text);
  if (typeof Buffer !== 'undefined') {
    return Buffer.from(bytes).toString('base64');
  }
  let binary = '';
  for (let i = 0; i < bytes.length; i++) {
    binary += String.fromCharCode(bytes[i]!);
  }
  return btoa(binary);
}

/**
 * Splits a base64 string into chunks well below Linux's 128 KiB MAX_ARG_STRLEN limit.
 */
export function splitBase64Chunks(b64: string, chunkSize = 48_000): string[] {
  if (!b64) return [];
  const safeSize = Math.max(1024, chunkSize);
  const chunks: string[] = [];
  for (let i = 0; i < b64.length; i += safeSize) {
    chunks.push(b64.slice(i, i + safeSize));
  }
  return chunks;
}

/**
 * Generates a short alphanumeric nonce for command delimiters and isolated prompts.
 */
export function createSafeNonce(prefix = 'boba'): string {
  const ts = Date.now().toString(36);
  const rnd = Math.random().toString(36).slice(2, 10);
  return `${prefix}_${ts}_${rnd}`;
}
