import {
  isValidArchiveName,
  isValidPeerName,
  isValidPortNumber,
  isValidWgCidr,
  isValidWgInterfaceName,
  isValidWgPublicKey,
  shellQuote,
} from './shellSafe.ts';

function assertValidInterface(iface?: string): string {
  const name = (iface || 'wg0').trim();
  if (!isValidWgInterfaceName(name)) {
    throw new Error(`Invalid WireGuard interface name: ${name}`);
  }
  return name;
}

/**
 * Suggest the next unused WireGuard interface name (wg0, wg1, wg2, ...).
 */
export function suggestNextInterfaceName(existingInterfaces: string[] = []): string {
  const used = new Set(existingInterfaces.map(s => s.trim()).filter(Boolean));
  for (let i = 0; i < 100; i++) {
    const candidate = `wg${i}`;
    if (!used.has(candidate)) return candidate;
  }
  return 'wg-srv';
}

/**
 * Suggest a default /24 IPv4 gateway subnet that does not match an existing server subnet.
 */
export function suggestUnusedSubnet(existingAddress?: string): string {
  const existingNet = existingAddress ? parseIpv4Subnet(existingAddress).networkCidr : '';
  const candidates = ['10.99.0.1/24', '10.100.0.1/24', '10.101.0.1/24', '10.102.0.1/24', '10.8.0.1/24'];
  for (const c of candidates) {
    if (parseIpv4Subnet(c).networkCidr !== existingNet) {
      return c;
    }
  }
  return '10.103.0.1/24';
}

export interface WireguardPeer {
  name: string;
  publicKey: string;
  presharedKey?: string;
  allowedIps: string;
  endpoint?: string;
  latestHandshake?: string;
  transferRx?: string;
  transferTx?: string;
  isActive?: boolean;
  isDisabled?: boolean;
  clientPrivateKey?: string;
}

export interface WireguardBackupItem {
  filename: string;
  sizeBytes: number;
  modifiedAt: string;
}

export interface WireguardHealthCheckItem {
  id: string;
  label: string;
  value: string;
  status: 'ok' | 'warn' | 'fail' | 'info';
  hint?: string;
}

export interface WireguardHealthCheckResult {
  items: WireguardHealthCheckItem[];
  summary: { ok: number; warn: number; fail: number };
  clientIsolationActive: boolean;
}

export interface WireguardServerStatus {
  isInstalled: boolean;
  isActive: boolean;
  hasConfig?: boolean;
  hasWgQuick?: boolean;
  configAccessDenied?: boolean;
  mode?: 'server' | 'client' | 'unknown';
  availableInterfaces?: string[];
  interfaceName: string;
  serverPublicKey?: string;
  serverPrivateKey?: string;
  serverAddress: string;
  listenPort: number;
  mtu?: number;
  peers: WireguardPeer[];
}

export interface WireguardInstallOptions {
  interfaceName?: string;
  serverAddress?: string;
  listenPort?: number;
  publicIpOrDomain: string;
  serverPrivateKey?: string;
  serverPublicKey?: string;
  dns?: string;
  mtu?: number;
  optimizeNetwork?: boolean;
  isolateClients?: boolean;
}

export interface WireguardOptimizeOptions {
  interfaceName?: string;
  mtu?: number;
  hasIpv6?: boolean;
  applySysctl?: boolean;
  applyMssClamping?: boolean;
  isolateClients?: boolean;
}

export interface WireguardAddPeerOptions {
  interfaceName?: string;
  name: string;
  clientIp: string;
  dns?: string;
  allowedIpsRouting?: 'split' | 'full' | 'custom';
  customAllowedIps?: string;
  usePresharedKey?: boolean;
  presharedKey?: string;
  clientPrivateKey?: string;
  clientPublicKey?: string;
  mtu?: number;
  persistentKeepalive?: number;
}

export interface WireguardClientConfig {
  name: string;
  clientPrivateKey: string;
  clientAddress: string;
  dns: string;
  serverPublicKey: string;
  presharedKey?: string;
  serverEndpoint: string;
  allowedIps: string;
  mtu?: number;
  persistentKeepalive?: number;
  rawConfig: string;
}

/**
 * Validate and normalize WireGuard MTU (1280..1500 per IPv6 minimum / Ethernet max).
 */
export function normalizeMtu(value?: number | string | null): number | undefined {
  if (value === undefined || value === null || String(value).trim() === '') return undefined;
  const parsed = Number(value);
  if (!Number.isInteger(parsed) || parsed < 1280 || parsed > 1500) {
    throw new Error(`Invalid WireGuard MTU: ${value}. Must be an integer between 1280 and 1500.`);
  }
  return parsed;
}

/**
 * Validate and normalize PersistentKeepalive seconds (0 disables keepalive; 1..65535 enables).
 */
export function normalizeKeepalive(value?: number | string | null, defaultValue = 25): number {
  if (value === undefined || value === null || String(value).trim() === '') return defaultValue;
  const parsed = Number(value);
  if (!Number.isInteger(parsed) || parsed < 0 || parsed > 65535) {
    throw new Error(`Invalid PersistentKeepalive: ${value}. Must be an integer between 0 and 65535.`);
  }
  return parsed;
}

export interface WireguardIpv4Subnet {
  gatewayIp: string;
  prefix: number;
  networkCidr: string;
  baseSubnet: string;
  exampleClientIp: string;
  networkInt: number;
  broadcastInt: number;
  gatewayInt: number;
  maskInt: number;
}

export interface WireguardIpv6Subnet {
  gatewayIp: string;
  prefix: number;
  networkCidr: string;
  exampleClientIp: string;
  networkInt: bigint;
  gatewayInt: bigint;
  maskInt: bigint;
}

export interface WireguardServerSubnets {
  ipv4: WireguardIpv4Subnet;
  ipv6: WireguardIpv6Subnet | null;
  splitAllowedIps: string;
  fullAllowedIps: string;
}

const IPV6_MAX = (1n << 128n) - 1n;

export function parseIpv6ToBigInt(ip: string): bigint | null {
  const raw = ip.trim().toLowerCase();
  if (!raw || raw.includes('.') || !/^[0-9a-f:]+$/.test(raw)) return null;
  const doubleColonParts = raw.split('::');
  if (doubleColonParts.length > 2) return null;

  let groups: string[];
  if (doubleColonParts.length === 2) {
    const left = doubleColonParts[0] ? doubleColonParts[0].split(':') : [];
    const right = doubleColonParts[1] ? doubleColonParts[1].split(':') : [];
    const missing = 8 - (left.length + right.length);
    if (missing < 1) return null;
    groups = [...left, ...Array(missing).fill('0'), ...right];
  } else {
    groups = raw.split(':');
    if (groups.length !== 8) return null;
  }

  let result = 0n;
  for (const g of groups) {
    if (!/^[0-9a-f]{1,4}$/.test(g)) return null;
    result = (result << 16n) | BigInt(parseInt(g, 16));
  }
  return result;
}

export function bigIntToIpv6(value: bigint): string {
  const normalized = value & IPV6_MAX;
  const groups: number[] = [];
  for (let i = 7; i >= 0; i--) {
    groups.push(Number((normalized >> BigInt(i * 16)) & 0xffffn));
  }

  // RFC 5952: compress the longest run of >= 2 zero groups
  let bestStart = -1;
  let bestLen = 0;
  let curStart = -1;
  let curLen = 0;
  for (let i = 0; i < 8; i++) {
    if (groups[i] === 0) {
      if (curStart === -1) curStart = i;
      curLen++;
      if (curLen > bestLen) {
        bestStart = curStart;
        bestLen = curLen;
      }
    } else {
      curStart = -1;
      curLen = 0;
    }
  }

  if (bestLen < 2) {
    return groups.map(g => g.toString(16)).join(':');
  }
  const left = groups.slice(0, bestStart).map(g => g.toString(16)).join(':');
  const right = groups.slice(bestStart + bestLen).map(g => g.toString(16)).join(':');
  return `${left}::${right}`;
}

/**
 * Parse an IPv6 CIDR entry from a server Address string (e.g. "10.7.0.1/24, fd42:42:42::1/64").
 * Returns null if the server has no IPv6 address configured.
 */
export function parseIpv6Subnet(addressOrSubnet?: string): WireguardIpv6Subnet | null {
  const entries = String(addressOrSubnet || '')
    .split(',')
    .map(s => s.trim())
    .filter(Boolean);

  const selected = entries.find(e => e.includes(':'));
  if (!selected) return null;

  const parts = selected.split('/');
  if (parts.length > 2) return null;
  const ipPart = parts[0] || '';
  const prefixPart = parts[1] ?? '64';
  if (!/^\d{1,3}$/.test(prefixPart)) return null;

  const gatewayInt = parseIpv6ToBigInt(ipPart);
  if (gatewayInt === null) return null;
  const prefix = Number(prefixPart);
  if (!Number.isInteger(prefix) || prefix < 0 || prefix > 128) return null;

  const hostBits = BigInt(128 - prefix);
  const maskInt = prefix === 0 ? 0n : ((IPV6_MAX << hostBits) & IPV6_MAX);
  const networkInt = gatewayInt & maskInt;
  const maxHost = networkInt | ((~maskInt) & IPV6_MAX);

  let exampleInt = networkInt + 2n;
  if (prefix >= 127) {
    exampleInt = gatewayInt;
  } else if (exampleInt === gatewayInt || exampleInt > maxHost) {
    exampleInt = networkInt + 1n;
    if (exampleInt === gatewayInt || exampleInt > maxHost) {
      exampleInt = gatewayInt;
    }
  }

  return {
    gatewayIp: bigIntToIpv6(gatewayInt),
    prefix,
    networkCidr: `${bigIntToIpv6(networkInt)}/${prefix}`,
    exampleClientIp: `${bigIntToIpv6(exampleInt)}/128`,
    networkInt,
    gatewayInt,
    maskInt,
  };
}

/**
 * Extract both IPv4 and optional IPv6 subnets plus split/full AllowedIPs strings.
 */
export function parseServerSubnets(addressOrSubnet?: string): WireguardServerSubnets {
  const ipv4 = parseIpv4Subnet(addressOrSubnet);
  const ipv6 = parseIpv6Subnet(addressOrSubnet);
  return {
    ipv4,
    ipv6,
    splitAllowedIps: ipv6 ? `${ipv4.networkCidr}, ${ipv6.networkCidr}` : ipv4.networkCidr,
    fullAllowedIps: ipv6 ? '0.0.0.0/0, ::/0' : '0.0.0.0/0',
  };
}

/**
 * Canonicalize a single IPv4/IPv6 address (with or without CIDR prefix) for duplicate comparison.
 */
export function canonicalizeIpHost(ipOrCidr: string): string {
  const host = (ipOrCidr.split('/')[0] || '').trim().toLowerCase();
  if (!host) return '';
  if (host.includes(':')) {
    const parsed = parseIpv6ToBigInt(host);
    return parsed !== null ? bigIntToIpv6(parsed) : host;
  }
  const parsed = ipv4ToInt(host);
  return parsed !== null ? intToIpv4(parsed) : host;
}

function ipv4ToInt(ip: string): number | null {
  const parts = ip.trim().split('.');
  if (parts.length !== 4) return null;
  let value = 0;
  for (const part of parts) {
    if (!/^\d{1,3}$/.test(part)) return null;
    const octet = Number(part);
    if (octet < 0 || octet > 255) return null;
    value = ((value << 8) | octet) >>> 0;
  }
  return value;
}

function intToIpv4(value: number): string {
  return [
    (value >>> 24) & 255,
    (value >>> 16) & 255,
    (value >>> 8) & 255,
    value & 255,
  ].join('.');
}

/**
 * Parse an IPv4 CIDR (including dual-stack comma-separated values like
 * "10.7.0.1/24, fd42::1/64") or a legacy 3-octet base like "10.99.0".
 */
export function parseIpv4Subnet(addressOrSubnet?: string): WireguardIpv4Subnet {
  const fallback = '10.99.0.1/24';
  const entries = String(addressOrSubnet || '')
    .split(',')
    .map(s => s.trim())
    .filter(Boolean);

  let selected = entries.find(e => e.includes('.')) || fallback;

  // Support legacy 3-octet subnet strings (e.g. "10.99.0")
  if (/^\d{1,3}\.\d{1,3}\.\d{1,3}$/.test(selected)) {
    selected = `${selected}.1/24`;
  } else if (!selected.includes('/')) {
    selected = `${selected}/24`;
  }

  const [ipPart = '', prefixPart = '24'] = selected.split('/');
  const parsedIp = ipv4ToInt(ipPart);
  const parsedPrefix = Number(prefixPart);

  const gatewayInt = parsedIp ?? ipv4ToInt('10.99.0.1')!;
  const prefix = Number.isInteger(parsedPrefix) && parsedPrefix >= 0 && parsedPrefix <= 32
    ? parsedPrefix
    : 24;
  const maskInt = prefix === 0 ? 0 : (0xffffffff << (32 - prefix)) >>> 0;
  const networkInt = (gatewayInt & maskInt) >>> 0;
  const broadcastInt = (networkInt | (~maskInt >>> 0)) >>> 0;

  let exampleInt = networkInt + 2;
  if (prefix >= 31) {
    exampleInt = gatewayInt;
  } else if (exampleInt === gatewayInt || exampleInt >= broadcastInt) {
    exampleInt = networkInt + 1;
    if (exampleInt === gatewayInt || exampleInt >= broadcastInt) {
      exampleInt = gatewayInt;
    }
  }

  const networkIp = intToIpv4(networkInt);
  const octets = networkIp.split('.');

  return {
    gatewayIp: intToIpv4(gatewayInt),
    prefix,
    networkCidr: `${networkIp}/${prefix}`,
    baseSubnet: `${octets[0]}.${octets[1]}.${octets[2]}`,
    exampleClientIp: `${intToIpv4(exampleInt >>> 0)}/32`,
    networkInt,
    broadcastInt,
    gatewayInt,
    maskInt,
  };
}

/**
 * Separate sudo authentication (run once at script start) from the inline `sudo ` prefix
 * so pipes (`|`), `&&`, `||`, and subshells are never broken by `;`.
 */
export function buildSudoParts(useSudo: boolean, sudoPass?: string): { auth: string; sudo: string } {
  if (!useSudo) return { auth: '', sudo: '' };
  const auth = sudoPass && sudoPass.length > 0
    ? `printf '%s\\n' ${shellQuote(sudoPass)} | sudo -S -p '' -v || { echo "SUDO_AUTH_FAILED" >&2; exit 1; }`
    : '';
  return { auth, sudo: 'sudo ' };
}

/**
 * Format sudo prefix and optional non-interactive auth
 */
export function formatSudoPrefix(useSudo: boolean, sudoPass?: string): string {
  const { auth, sudo } = buildSudoParts(useSudo, sudoPass);
  return auth ? `${auth} ; ${sudo}` : sudo;
}

/**
 * Extract client name from WireGuard comment formats:
 * - angristan: "### Client hari"
 * - standard: "### Client: hari" or "# Client: hari" or "# Client hari"
 * - wg-easy: "# Friendly Name: hari" or "# Friendly Name hari"
 * - pivpn / others: "### begin hari ###" or "# BEGIN_PEER hari"
 * - generic: "# User: hari", "# Peer: hari", "# Name: hari", or "### hari" / "# hari"
 */
export function extractClientCommentName(line: string, explicitPrefixOnly = false): string | null {
  const trimmed = line.trim();
  if (!trimmed.startsWith('#')) return null;

  // 1. Explicit prefixes: Client, Friendly Name, User, Peer, Name, BEGIN_PEER, begin, etc.
  const prefixMatch = trimmed.match(
    /^(?:###|#+)\s*(?:Client|client|Friendly Name|friendly-name|User|user|Peer|peer|Name|name|BEGIN_PEER|begin|\[Client\]|\[Peer\])\s*[:=]?\s*([^#]+?)(?:\s*###|\s*#+)?$/i
  );
  if (prefixMatch && prefixMatch[1]?.trim()) {
    const candidate = prefixMatch[1].trim();
    if (!/^(Interface|Server|Peers|Config|Configuration|End|END)$/i.test(candidate)) {
      return candidate;
    }
  }

  if (explicitPrefixOnly) return null;

  // 2. Direct simple comment e.g. "### hari" or "# hari"
  const simpleMatch = trimmed.match(/^(?:###|#)\s*([a-zA-Z0-9_\-\.\@\s]+?)(?:\s*###)?$/);
  if (simpleMatch && simpleMatch[1]?.trim()) {
    const candidate = simpleMatch[1].trim();
    if (!/^(Interface|Server|Peers|Config|Configuration|End|END|Peer|Client|Client:|Address|PrivateKey|ListenPort|PostUp|PostDown|SaveConfig)$/i.test(candidate)) {
      return candidate;
    }
  }

  return null;
}

/**
 * Command to check WireGuard installation, service status, and configuration
 */
export function buildWireguardStatusCheckCommand(
  useSudo = false,
  sudoPass?: string,
  interfaceName = 'wg0'
): string {
  const iface = assertValidInterface(interfaceName);
  const { auth, sudo } = buildSudoParts(useSudo, sudoPass);
  const sudoAuth = auth || (useSudo ? 'sudo -v 2>/dev/null || true' : '');
  const confPath = `/etc/wireguard/${iface}.conf`;
  const listInterfaces = `{ ${sudo}wg show interfaces 2>/dev/null || true ; ${sudo}find /etc/wireguard -maxdepth 1 -type f -name '*.conf' 2>/dev/null | sed 's|.*/||; s|\\.conf$||' || true ; } | tr ' ' '\\n' | grep -E '^[a-zA-Z0-9][a-zA-Z0-9_-]{0,14}$' | sort -u | tr '\\n' ' '`;

  return [
    sudoAuth,
    'echo "---WG_CHECK_START---"',
    `echo "TARGET_IFACE=${iface}"`,
    'command -v wg >/dev/null 2>&1 && echo "INSTALLED=true" || echo "INSTALLED=false"',
    'command -v wg-quick >/dev/null 2>&1 && echo "WG_QUICK=true" || echo "WG_QUICK=false"',
    `printf 'INTERFACES=' ; ${listInterfaces} ; echo ''`,
    `${sudo}test -f ${confPath} 2>/dev/null && echo "HAS_CONFIG=true" || echo "HAS_CONFIG=false"`,
    `test -d /etc/wireguard && ! ${sudo}test -r /etc/wireguard 2>/dev/null && echo "CONFIG_DENIED=true" || echo "CONFIG_DENIED=false"`,
    `${sudo}wg show ${iface} 2>/dev/null || wg show ${iface} 2>/dev/null || echo "WG_DOWN"`,
    'echo "---WG_CONF_START---"',
    `${sudo}cat ${confPath} 2>/dev/null || cat ${confPath} 2>/dev/null || echo ""`,
    'echo "---WG_CHECK_END---"',
  ].filter(Boolean).join(' ; ');
}

/**
 * Parse output from buildWireguardStatusCheckCommand
 */
export function parseWireguardStatus(rawOutput: string): WireguardServerStatus {
  const isInstalled = rawOutput.includes('INSTALLED=true') || (!rawOutput.includes('INSTALLED=false') && rawOutput.includes('interface:'));
  const hasWgQuick = rawOutput.includes('WG_QUICK=false') ? false : true;
  const hasConfigFlag = rawOutput.includes('HAS_CONFIG=true')
    ? true
    : rawOutput.includes('HAS_CONFIG=false')
      ? false
      : undefined;
  const configDeniedFlag = rawOutput.includes('CONFIG_DENIED=true');
  const targetIfaceMatch = rawOutput.match(/^TARGET_IFACE=([a-zA-Z0-9][a-zA-Z0-9_\-]{0,14})$/m);
  const interfacesMatch = rawOutput.match(/^INTERFACES=(.*)$/m);
  const sortWgInterfaces = (list: string[]): string[] =>
    list.sort((a, b) => {
      if (a === 'wg0') return -1;
      if (b === 'wg0') return 1;
      const aWg = /^wg(\d+)$/.exec(a);
      const bWg = /^wg(\d+)$/.exec(b);
      if (aWg && bWg) return Number(aWg[1]) - Number(bWg[1]);
      if (aWg) return -1;
      if (bWg) return 1;
      return a.localeCompare(b, undefined, { numeric: true });
    });
  const parsedInterfaces = interfacesMatch?.[1]
    ? Array.from(new Set(
        interfacesMatch[1]
          .trim()
          .split(/\s+/)
          .filter(name => isValidWgInterfaceName(name))
      ))
    : [];

  let isActive = false;
  let sawInterfaceSection = false;
  let hasConfListenPort = false;
  let hasConfPeerEndpoint = false;
  let interfaceName = targetIfaceMatch?.[1] || 'wg0';
  let serverPublicKey: string | undefined;
  let serverPrivateKey: string | undefined;
  let serverAddress = '10.99.0.1/24';
  let listenPort = 51820;
  let hasRuntimeListenPort = false;
  let mtu: number | undefined;

  // Map to hold peers from config and runtime
  const peerMap = new Map<string, WireguardPeer>();

  const lines = rawOutput.split('\n');
  let inConfSection = false;
  let inInterface = false;
  let inDisabledPeer = false;
  let currentRuntimePeer: WireguardPeer | null = null;
  let pendingClientName = '';
  let currentConfPeer: { name?: string; publicKey?: string; presharedKey?: string; allowedIps?: string; isDisabled?: boolean } | null = null;

  const flushConfPeer = () => {
    if (!currentConfPeer || !currentConfPeer.publicKey) return;
    const existing = peerMap.get(currentConfPeer.publicKey);
    if (existing) {
      if (currentConfPeer.name) existing.name = currentConfPeer.name;
      if (currentConfPeer.presharedKey && !existing.presharedKey) {
        existing.presharedKey = currentConfPeer.presharedKey;
      }
      if (currentConfPeer.allowedIps && (!existing.allowedIps || existing.allowedIps === '(none)')) {
        existing.allowedIps = currentConfPeer.allowedIps;
      }
      if (currentConfPeer.isDisabled) {
        existing.isDisabled = true;
        existing.isActive = false;
      }
    } else {
      peerMap.set(currentConfPeer.publicKey, {
        name: currentConfPeer.name || `User-${peerMap.size + 1}`,
        publicKey: currentConfPeer.publicKey,
        presharedKey: currentConfPeer.presharedKey,
        allowedIps: currentConfPeer.allowedIps || '',
        ...(currentConfPeer.isDisabled ? { isDisabled: true, isActive: false } : {}),
      });
    }
    currentConfPeer = null;
  };

  for (let i = 0; i < lines.length; i++) {
    const line = lines[i]!.trim();

    if (line === '---WG_CONF_START---') {
      if (currentRuntimePeer) {
        peerMap.set(currentRuntimePeer.publicKey, currentRuntimePeer);
        currentRuntimePeer = null;
      }
      inConfSection = true;
      continue;
    }

    if (line === '---WG_CHECK_END---') {
      flushConfPeer();
      inConfSection = false;
      inInterface = false;
      inDisabledPeer = false;
      continue;
    }

    if (!inConfSection) {
      // Parsing wg show
      if (line.startsWith('interface:')) {
        isActive = true;
        interfaceName = line.replace('interface:', '').trim() || 'wg0';
      } else if (line.startsWith('public key:') && !currentRuntimePeer) {
        serverPublicKey = line.replace('public key:', '').trim();
      } else if (line.startsWith('listening port:')) {
        const p = parseInt(line.replace('listening port:', '').trim(), 10);
        if (!isNaN(p)) {
          listenPort = p;
          hasRuntimeListenPort = true;
        }
      } else if (line.startsWith('peer:')) {
        if (currentRuntimePeer) {
          peerMap.set(currentRuntimePeer.publicKey, currentRuntimePeer);
        }
        const pubKey = line.replace('peer:', '').trim();
        currentRuntimePeer = {
          name: '',
          publicKey: pubKey,
          allowedIps: '',
        };
      } else if (currentRuntimePeer) {
        if (line.startsWith('endpoint:')) {
          currentRuntimePeer.endpoint = line.replace('endpoint:', '').trim();
        } else if (line.startsWith('allowed ips:')) {
          currentRuntimePeer.allowedIps = line.replace('allowed ips:', '').trim();
        } else if (line.startsWith('latest handshake:')) {
          const hs = line.replace('latest handshake:', '').trim();
          currentRuntimePeer.latestHandshake = hs;
          // Determine if handshake happened recently (< 3 minutes)
          if (hs && !/(year|month|week|day|hour)/i.test(hs)) {
            const minMatch = hs.match(/(\d+)\s*minute/i);
            if (!minMatch || parseInt(minMatch[1] || '0', 10) < 3) {
              currentRuntimePeer.isActive = true;
            }
          }
        } else if (line.startsWith('transfer:')) {
          const parts = line.replace('transfer:', '').trim().split(',');
          if (parts[0]) currentRuntimePeer.transferRx = parts[0].trim();
          if (parts[1]) currentRuntimePeer.transferTx = parts[1].trim();
        }
      }
    } else {
      // Parsing /etc/wireguard/<iface>.conf
      if (line === '# WG_DISABLED_BEGIN') {
        flushConfPeer();
        inInterface = false;
        inDisabledPeer = true;
        continue;
      }
      if (line === '# WG_DISABLED_END') {
        flushConfPeer();
        inDisabledPeer = false;
        continue;
      }

      const effectiveLine = inDisabledPeer && line.startsWith('#')
        ? line.replace(/^#\s?/, '').trim()
        : line;

      if (!inDisabledPeer) {
        // Inside [Interface], only accept explicit client headers (`### Client:`, `### begin`, `# User:`, etc.)
        // so generic comments like `# Auto generated server` never bleed into peer #1's name.
        const clientName = extractClientCommentName(line, inInterface);
        if (clientName) {
          inInterface = false;
          pendingClientName = clientName;
          continue;
        }
      }

      if (effectiveLine === '[Peer]') {
        flushConfPeer();
        inInterface = false;
        currentConfPeer = {
          name: pendingClientName,
          publicKey: '',
          presharedKey: undefined,
          allowedIps: '',
          ...(inDisabledPeer ? { isDisabled: true } : {}),
        };
        pendingClientName = '';
        continue;
      }

      if (!inDisabledPeer && line === '[Interface]') {
        flushConfPeer();
        inInterface = true;
        sawInterfaceSection = true;
        continue;
      }

      const addressMatch = inInterface ? line.match(/^Address\s*=\s*(.+)$/i) : null;
      const listenPortMatch = inInterface ? line.match(/^ListenPort\s*=\s*(\d+)$/i) : null;
      const mtuMatch = inInterface ? line.match(/^MTU\s*=\s*(\d+)$/i) : null;
      const privateKeyMatch = inInterface ? line.match(/^PrivateKey\s*=\s*(.+)$/i) : null;
      const publicKeyMatch = effectiveLine.match(/^PublicKey\s*=\s*(.+)$/i);
      const presharedKeyMatch = effectiveLine.match(/^PresharedKey\s*=\s*(.+)$/i);
      const allowedIpsMatch = effectiveLine.match(/^AllowedIPs\s*=\s*(.+)$/i);
      const peerEndpointMatch = !inInterface ? effectiveLine.match(/^Endpoint\s*=\s*(.+)$/i) : null;

      if (addressMatch?.[1]) {
        serverAddress = addressMatch[1].trim() || serverAddress;
      } else if (listenPortMatch?.[1]) {
        hasConfListenPort = true;
        const p = parseInt(listenPortMatch[1].trim(), 10);
        if (!isNaN(p)) listenPort = p;
      } else if (mtuMatch?.[1]) {
        const m = parseInt(mtuMatch[1].trim(), 10);
        if (!isNaN(m) && m >= 1280 && m <= 1500) mtu = m;
      } else if (privateKeyMatch?.[1]) {
        serverPrivateKey = privateKeyMatch[1].trim();
      } else if (peerEndpointMatch?.[1]) {
        hasConfPeerEndpoint = true;
      } else if (publicKeyMatch?.[1]) {
        const pubKey = publicKeyMatch[1].trim();
        if (currentConfPeer) {
          currentConfPeer.publicKey = pubKey;
          if (pendingClientName && !currentConfPeer.name) {
            currentConfPeer.name = pendingClientName;
            pendingClientName = '';
          }
        } else {
          currentConfPeer = {
            name: pendingClientName,
            publicKey: pubKey,
            presharedKey: undefined,
            allowedIps: '',
          };
          pendingClientName = '';
        }
      } else if (presharedKeyMatch?.[1]) {
        const psk = presharedKeyMatch[1].trim();
        if (currentConfPeer && psk && psk !== '(hidden)') {
          currentConfPeer.presharedKey = psk;
        }
      } else if (allowedIpsMatch?.[1]) {
        const ips = allowedIpsMatch[1].trim();
        if (currentConfPeer) {
          currentConfPeer.allowedIps = ips;
        }
      }
    }
  }

  flushConfPeer();

  if (currentRuntimePeer) {
    const existing = peerMap.get(currentRuntimePeer.publicKey);
    if (existing) {
      existing.endpoint = currentRuntimePeer.endpoint;
      existing.latestHandshake = currentRuntimePeer.latestHandshake;
      existing.transferRx = currentRuntimePeer.transferRx;
      existing.transferTx = currentRuntimePeer.transferTx;
      existing.isActive = currentRuntimePeer.isActive;
    } else {
      peerMap.set(currentRuntimePeer.publicKey, currentRuntimePeer);
    }
  }

  // Ensure every peer has a readable name
  const peers: WireguardPeer[] = Array.from(peerMap.values()).map((p, idx) => ({
    ...p,
    name: p.name || `User-${idx + 1} (${p.publicKey.substring(0, 6)}...)`,
  }));

  const hasConfig = hasConfigFlag === true || isActive || sawInterfaceSection
    ? true
    : hasConfigFlag === false
      ? false
      : true;
  const configAccessDenied = configDeniedFlag && !isActive && !sawInterfaceSection;
  const mode: 'server' | 'client' | 'unknown' = hasConfListenPort
    ? 'server'
    : hasConfPeerEndpoint
      ? 'client'
      : 'unknown';
  if (mode === 'client' && !hasConfListenPort && !hasRuntimeListenPort) {
    listenPort = 0;
  }

  const finalInterfaces = new Set(parsedInterfaces);
  if ((isActive || hasConfigFlag === true || sawInterfaceSection) && isValidWgInterfaceName(interfaceName)) {
    finalInterfaces.add(interfaceName);
  }
  const availableInterfaces = finalInterfaces.size > 0
    ? sortWgInterfaces(Array.from(finalInterfaces))
    : undefined;

  return {
    isInstalled,
    isActive,
    hasConfig,
    hasWgQuick,
    configAccessDenied,
    mode,
    ...(availableInterfaces ? { availableInterfaces } : {}),
    interfaceName,
    serverPublicKey,
    serverPrivateKey,
    serverAddress,
    listenPort,
    ...(mtu !== undefined ? { mtu } : {}),
    peers,
  };
}

/**
 * Calculate the next available IPv4 host IP in the server subnet.
 * Accepts a full CIDR (e.g. "10.7.0.1/24", "10.7.0.1/24, fd42::1/64") or a legacy 3-octet base ("10.99.0").
 */
export function getNextAvailableIp(peers: WireguardPeer[], serverAddressOrBase = '10.99.0'): string {
  const subnet = parseIpv4Subnet(serverAddressOrBase);
  const usedIps = new Set<number>();
  usedIps.add(subnet.gatewayInt);

  for (const peer of peers) {
    if (!peer.allowedIps) continue;
    const ips = peer.allowedIps.split(',');
    for (const ipStr of ips) {
      const match = ipStr.trim().match(/^(\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3})(?:\/\d+)?$/);
      if (!match?.[1]) continue;
      const ipInt = ipv4ToInt(match[1]);
      if (ipInt !== null && ((ipInt & subnet.maskInt) >>> 0) === subnet.networkInt) {
        usedIps.add(ipInt);
      }
    }
  }

  const start = subnet.networkInt + 1;
  const end = subnet.broadcastInt - 1;
  const maxIterations = Math.min(Math.max(0, end - start + 1), 65536);

  // Prefer starting from network+2 (standard .2 for clients) when available in /24 or larger
  const preferredStart = subnet.prefix <= 30 && start + 1 <= end ? start + 1 : start;
  for (let i = 0; i < maxIterations; i++) {
    const candidate = (preferredStart + i) >>> 0;
    if (candidate > end) break;
    if (!usedIps.has(candidate)) {
      return `${intToIpv4(candidate)}/32`;
    }
  }
  if (preferredStart > start && !usedIps.has(start >>> 0)) {
    return `${intToIpv4(start >>> 0)}/32`;
  }

  const fallback = end >= start ? end : subnet.gatewayInt;
  return `${intToIpv4(fallback >>> 0)}/32`;
}

/**
 * Calculate the next available IPv6 host address in the server's IPv6 subnet.
 * Returns null if the server does not have an IPv6 address configured.
 */
export function getNextAvailableIpv6(peers: WireguardPeer[], serverAddress?: string): string | null {
  const subnet = parseIpv6Subnet(serverAddress);
  if (!subnet) return null;

  const usedIps = new Set<bigint>();
  usedIps.add(subnet.gatewayInt);

  for (const peer of peers) {
    if (!peer.allowedIps) continue;
    const ips = peer.allowedIps.split(',');
    for (const ipStr of ips) {
      const host = (ipStr.trim().split('/')[0] || '').trim();
      if (!host.includes(':')) continue;
      const ipInt = parseIpv6ToBigInt(host);
      if (ipInt !== null && (ipInt & subnet.maskInt) === subnet.networkInt) {
        usedIps.add(ipInt);
      }
    }
  }

  const hostBits = BigInt(128 - subnet.prefix);
  const maxHost = subnet.networkInt | ((~subnet.maskInt) & IPV6_MAX);
  const start = subnet.prefix >= 127 ? subnet.networkInt : subnet.networkInt + 1n;
  const preferredStart = subnet.prefix <= 126 && start + 1n <= maxHost ? start + 1n : start;

  const maxIterations = hostBits >= 16n ? 65536 : Number(maxHost - start + 1n);
  for (let i = 0; i < maxIterations; i++) {
    const candidate = preferredStart + BigInt(i);
    if (candidate > maxHost) break;
    if (!usedIps.has(candidate)) {
      return `${bigIntToIpv6(candidate)}/128`;
    }
  }
  if (preferredStart > start && !usedIps.has(start)) {
    return `${bigIntToIpv6(start)}/128`;
  }
  return `${bigIntToIpv6(subnet.gatewayInt)}/128`;
}

/**
 * Calculate the next available client Address string (IPv4 only, or dual-stack "IPv4/32, IPv6/128").
 */
export function getNextAvailableClientAddress(peers: WireguardPeer[], serverAddress = '10.99.0.1/24'): string {
  const ipv4 = getNextAvailableIp(peers, serverAddress);
  const ipv6 = getNextAvailableIpv6(peers, serverAddress);
  return ipv6 ? `${ipv4}, ${ipv6}` : ipv4;
}

/**
 * Generate client configuration file (.conf)
 */
export function generateClientConfigFile(opts: {
  name?: string;
  clientPrivateKey: string;
  clientAddress: string;
  dns?: string;
  serverPublicKey: string;
  presharedKey?: string;
  serverEndpoint: string;
  allowedIps?: string;
  mtu?: number;
  persistentKeepalive?: number;
}): string {
  const normalizedAddress = opts.clientAddress
    .split(',')
    .map(part => part.trim())
    .filter(Boolean)
    .map(part => {
      if (part.includes('/')) return part;
      return part.includes(':') ? `${part}/128` : `${part}/32`;
    })
    .join(', ');

  const cleanAddress = normalizedAddress || opts.clientAddress.trim();
  const cleanAllowedIps = opts.allowedIps || '10.99.0.0/24';
  const cleanDns = opts.dns || '1.1.1.1, 8.8.8.8';
  const cleanMtu = normalizeMtu(opts.mtu);
  const keepalive = normalizeKeepalive(opts.persistentKeepalive, 25);
  const cleanPsk = opts.presharedKey && opts.presharedKey.trim() !== '(hidden)'
    ? opts.presharedKey.trim()
    : '';

  const lines: string[] = [];
  if (opts.name) {
    lines.push(`# WireGuard Client: ${opts.name}`);
  }
  lines.push(
    '[Interface]',
    `PrivateKey = ${opts.clientPrivateKey}`,
    `Address = ${cleanAddress}`,
    `DNS = ${cleanDns}`,
  );
  if (cleanMtu !== undefined) {
    lines.push(`MTU = ${cleanMtu}`);
  }
  lines.push(
    '',
    '[Peer]',
    `PublicKey = ${opts.serverPublicKey}`,
  );
  if (cleanPsk) {
    lines.push(`PresharedKey = ${cleanPsk}`);
  }
  lines.push(
    `Endpoint = ${opts.serverEndpoint}`,
    `AllowedIPs = ${cleanAllowedIps}`,
  );
  if (keepalive > 0) {
    lines.push(`PersistentKeepalive = ${keepalive}`);
  }

  return lines.join('\n') + '\n';
}

function buildSysctlMergeSnippet(sudo: string, entries: string[]): string {
  const lines = entries.map((e) => shellQuote(e)).join(' ');
  return `${sudo}mkdir -p /etc/sysctl.d
${sudo}touch /etc/sysctl.d/99-wireguard.conf
for _kv in ${lines}; do
  _k="\${_kv%%=*}"
  if ${sudo}grep -qE "^[[:space:]]*\${_k}[[:space:]]*=" /etc/sysctl.d/99-wireguard.conf 2>/dev/null; then
    ${sudo}sed -i "s|^[[:space:]]*\${_k}[[:space:]]*=.*|\${_kv}|" /etc/sysctl.d/99-wireguard.conf
  else
    printf '%s\\n' "$_kv" | ${sudo}tee -a /etc/sysctl.d/99-wireguard.conf >/dev/null
  fi
done`;
}

function buildSysctlEntries(hasIpv6: boolean, optimizeNetwork: boolean): string[] {
  const entries = ['net.ipv4.ip_forward=1'];
  if (hasIpv6) {
    entries.push('net.ipv6.conf.all.forwarding=1');
  }
  if (optimizeNetwork) {
    entries.push(
      'net.core.rmem_max=26214400',
      'net.core.wmem_max=26214400',
      'net.core.rmem_default=1048576',
      'net.core.wmem_default=1048576',
      'net.core.netdev_max_backlog=5000',
      'net.ipv4.udp_rmem_min=16384',
      'net.ipv4.udp_wmem_min=16384',
      'net.ipv4.tcp_mtu_probing=1',
      'net.ipv4.conf.all.rp_filter=2',
      'net.ipv4.conf.default.rp_filter=2',
    );
  }
  return entries;
}

function buildBbrAppendSnippet(sudo: string): string {
  return `${sudo}modprobe tcp_bbr 2>/dev/null || true
if grep -qw bbr /proc/sys/net/ipv4/tcp_available_congestion_control 2>/dev/null; then
  ${buildSysctlMergeSnippet(sudo, ['net.core.default_qdisc=fq', 'net.ipv4.tcp_congestion_control=bbr'])}
fi`;
}

/**
 * Script to install WireGuard and configure server wg0
 */
export function buildInstallWireguardScript(
  options: WireguardInstallOptions,
  useSudo = false,
  sudoPass?: string
): string {
  const iface = assertValidInterface(options.interfaceName);
  const confPath = `/etc/wireguard/${iface}.conf`;
  const { auth, sudo } = buildSudoParts(useSudo, sudoPass);
  const authLine = auth ? `${auth}\n` : '';
  const serverAddress = options.serverAddress || '10.99.0.1/24';
  const listenPort = options.listenPort ?? 51820;
  const mtu = normalizeMtu(options.mtu);
  const optimizeNetwork = options.optimizeNetwork !== false;

  if (!isValidWgCidr(serverAddress)) {
    throw new Error(`Invalid WireGuard server address CIDR: ${serverAddress}`);
  }
  if (!isValidPortNumber(listenPort)) {
    throw new Error(`Invalid WireGuard listen port: ${listenPort}`);
  }
  if (options.serverPrivateKey && !isValidWgPublicKey(options.serverPrivateKey)) {
    throw new Error('Invalid WireGuard server private key format');
  }
  if (options.serverPublicKey && !isValidWgPublicKey(options.serverPublicKey)) {
    throw new Error('Invalid WireGuard server public key format');
  }

  const hasIpv6 = parseIpv6Subnet(serverAddress) !== null;
  const sysctlMerge = buildSysctlMergeSnippet(sudo, buildSysctlEntries(hasIpv6, optimizeNetwork));
  const sysctlFallback = hasIpv6
    ? `${sudo}sysctl -w net.ipv4.ip_forward=1 2>/dev/null || true ; ${sudo}sysctl -w net.ipv6.conf.all.forwarding=1 2>/dev/null || true`
    : `${sudo}sysctl -w net.ipv4.ip_forward=1 2>/dev/null || true`;
  const bbrSnippet = optimizeNetwork ? `${buildBbrAppendSnippet(sudo)}\n` : '';
  const mssUpV4 = optimizeNetwork
    ? `; iptables -t mangle -A FORWARD -i ${iface} -p tcp --tcp-flags SYN,RST SYN -j TCPMSS --clamp-mss-to-pmtu 2>/dev/null || true; iptables -t mangle -A FORWARD -o ${iface} -p tcp --tcp-flags SYN,RST SYN -j TCPMSS --clamp-mss-to-pmtu 2>/dev/null || true`
    : '';
  const mssDownV4 = optimizeNetwork
    ? `; iptables -t mangle -D FORWARD -i ${iface} -p tcp --tcp-flags SYN,RST SYN -j TCPMSS --clamp-mss-to-pmtu 2>/dev/null || true; iptables -t mangle -D FORWARD -o ${iface} -p tcp --tcp-flags SYN,RST SYN -j TCPMSS --clamp-mss-to-pmtu 2>/dev/null || true`
    : '';
  const mssUpV6 = optimizeNetwork && hasIpv6
    ? `; ip6tables -t mangle -A FORWARD -i ${iface} -p tcp --tcp-flags SYN,RST SYN -j TCPMSS --clamp-mss-to-pmtu 2>/dev/null || true; ip6tables -t mangle -A FORWARD -o ${iface} -p tcp --tcp-flags SYN,RST SYN -j TCPMSS --clamp-mss-to-pmtu 2>/dev/null || true`
    : '';
  const mssDownV6 = optimizeNetwork && hasIpv6
    ? `; ip6tables -t mangle -D FORWARD -i ${iface} -p tcp --tcp-flags SYN,RST SYN -j TCPMSS --clamp-mss-to-pmtu 2>/dev/null || true; ip6tables -t mangle -D FORWARD -o ${iface} -p tcp --tcp-flags SYN,RST SYN -j TCPMSS --clamp-mss-to-pmtu 2>/dev/null || true`
    : '';
  const isoUpV4 = options.isolateClients
    ? `; iptables -I FORWARD 1 -i ${iface} -o ${iface} -j DROP 2>/dev/null || true`
    : '';
  const isoDownV4 = options.isolateClients
    ? `; iptables -D FORWARD -i ${iface} -o ${iface} -j DROP 2>/dev/null || true`
    : '';
  const isoUpV6 = options.isolateClients && hasIpv6
    ? `; ip6tables -I FORWARD 1 -i ${iface} -o ${iface} -j DROP 2>/dev/null || true`
    : '';
  const isoDownV6 = options.isolateClients && hasIpv6
    ? `; ip6tables -D FORWARD -i ${iface} -o ${iface} -j DROP 2>/dev/null || true`
    : '';
  const mtuLine = mtu !== undefined ? `MTU = ${mtu}\n` : '';
  const postUpLine = hasIpv6
    ? `PostUp = iptables -A FORWARD -i ${iface} -j ACCEPT; iptables -A FORWARD -o ${iface} -j ACCEPT; iptables -t nat -A POSTROUTING -o DEF_IFACE_PLACEHOLDER -j MASQUERADE${isoUpV4}${mssUpV4}; ip6tables -A FORWARD -i ${iface} -j ACCEPT 2>/dev/null || true; ip6tables -A FORWARD -o ${iface} -j ACCEPT 2>/dev/null || true; ip6tables -t nat -A POSTROUTING -o DEF_IFACE_PLACEHOLDER -j MASQUERADE 2>/dev/null || true${isoUpV6}${mssUpV6}`
    : `PostUp = iptables -A FORWARD -i ${iface} -j ACCEPT; iptables -A FORWARD -o ${iface} -j ACCEPT; iptables -t nat -A POSTROUTING -o DEF_IFACE_PLACEHOLDER -j MASQUERADE${isoUpV4}${mssUpV4}`;
  const postDownLine = hasIpv6
    ? `PostDown = iptables -D FORWARD -i ${iface} -j ACCEPT; iptables -D FORWARD -o ${iface} -j ACCEPT; iptables -t nat -D POSTROUTING -o DEF_IFACE_PLACEHOLDER -j MASQUERADE${isoDownV4}${mssDownV4}; ip6tables -D FORWARD -i ${iface} -j ACCEPT 2>/dev/null || true; ip6tables -D FORWARD -o ${iface} -j ACCEPT 2>/dev/null || true; ip6tables -t nat -D POSTROUTING -o DEF_IFACE_PLACEHOLDER -j MASQUERADE 2>/dev/null || true${isoDownV6}${mssDownV6}`
    : `PostDown = iptables -D FORWARD -i ${iface} -j ACCEPT; iptables -D FORWARD -o ${iface} -j ACCEPT; iptables -t nat -D POSTROUTING -o DEF_IFACE_PLACEHOLDER -j MASQUERADE${isoDownV4}${mssDownV4}`;

  return `
set -e
umask 077
${authLine}echo "=== 1. Memeriksa & Menginstal Paket WireGuard ==="
if ! command -v wg >/dev/null 2>&1 || ! command -v wg-quick >/dev/null 2>&1; then
  if command -v apt-get >/dev/null 2>&1; then
    ${sudo}env DEBIAN_FRONTEND=noninteractive apt-get update -y
    ${sudo}env DEBIAN_FRONTEND=noninteractive apt-get install -y wireguard wireguard-tools iptables iproute2
  elif command -v dnf >/dev/null 2>&1; then
    ${sudo}dnf install -y epel-release || true
    ${sudo}dnf install -y wireguard-tools iptables iproute || true
  elif command -v yum >/dev/null 2>&1; then
    ${sudo}yum install -y epel-release || true
    ${sudo}yum install -y wireguard-tools iptables iproute || true
  elif command -v pacman >/dev/null 2>&1; then
    ${sudo}pacman -Sy --noconfirm wireguard-tools iptables iproute2 || true
  elif command -v zypper >/dev/null 2>&1; then
    ${sudo}zypper --non-interactive install wireguard-tools iptables iproute2 || true
  elif command -v apk >/dev/null 2>&1; then
    ${sudo}apk add wireguard-tools iptables iproute2
  else
    echo "WG_INSTALL_FAILED: package manager tidak dikenali (instal wireguard-tools secara manual)" >&2
    exit 1
  fi
else
  echo "Paket wg & wg-quick sudah tersedia, melewati instalasi paket."
fi

if ! command -v wg >/dev/null 2>&1 || ! command -v wg-quick >/dev/null 2>&1; then
  echo "WG_INSTALL_FAILED: wg atau wg-quick belum tersedia setelah instalasi paket" >&2
  exit 1
fi

echo "=== 2. Mengaktifkan IP Forwarding & Optimasi Kernel ==="
${sysctlMerge}
${bbrSnippet}${sudo}sysctl -e -p /etc/sysctl.d/99-wireguard.conf 2>/dev/null || ${sudo}sysctl -p /etc/sysctl.d/99-wireguard.conf 2>/dev/null || { ${sysctlFallback}; }

echo "=== 3. Menyiapkan Kunci Server (${iface}) ==="
${sudo}mkdir -p /etc/wireguard
${sudo}chmod 700 /etc/wireguard

SERVER_PRIV=${shellQuote(options.serverPrivateKey || '')}
SERVER_PUB=${shellQuote(options.serverPublicKey || '')}

if [ -z "$SERVER_PRIV" ] || [ -z "$SERVER_PUB" ]; then
  SERVER_PRIV=$(wg genkey)
  SERVER_PUB=$(printf '%s' "$SERVER_PRIV" | wg pubkey)
fi

echo "=== 4. Mendeteksi Default Network Interface ==="
DEF_IFACE=$(ip route show default 2>/dev/null | awk '{for(i=1;i<NF;i++) if($i=="dev"){print $(i+1); exit}}')
[ -z "$DEF_IFACE" ] && DEF_IFACE=$(ip -6 route show default 2>/dev/null | awk '{for(i=1;i<NF;i++) if($i=="dev"){print $(i+1); exit}}')
[ -z "$DEF_IFACE" ] && DEF_IFACE="eth0"
echo "Interface default: $DEF_IFACE"

echo "=== 5. Membuat Konfigurasi ${confPath} ==="
${sudo}sh -c 'umask 077; cat > "${confPath}"' << 'EOF'
[Interface]
Address = ${serverAddress}
ListenPort = ${listenPort}
${mtuLine}PrivateKey = SERVER_PRIV_PLACEHOLDER
SaveConfig = false
${postUpLine}
${postDownLine}
EOF

${sudo}sed -i "s|SERVER_PRIV_PLACEHOLDER|$SERVER_PRIV|g" ${confPath}
${sudo}sed -i "s|DEF_IFACE_PLACEHOLDER|$DEF_IFACE|g" ${confPath}
${sudo}chmod 600 ${confPath}

echo "=== 6. Membuka Port Firewall UDP ==="
command -v ufw >/dev/null 2>&1 && ${sudo}ufw allow ${listenPort}/udp >/dev/null 2>&1 || true
command -v firewall-cmd >/dev/null 2>&1 && (${sudo}firewall-cmd --add-port=${listenPort}/udp --permanent >/dev/null 2>&1 ; ${sudo}firewall-cmd --reload >/dev/null 2>&1) || true

echo "=== 7. Mengaktifkan Service WireGuard ${iface} ==="
if command -v systemctl >/dev/null 2>&1; then
  ${sudo}systemctl stop wg-quick@${iface} 2>/dev/null || ${sudo}wg-quick down ${iface} 2>/dev/null || true
  if ! (${sudo}systemctl enable --now wg-quick@${iface} 2>/dev/null || ${sudo}wg-quick up ${iface}); then
    echo "WG_INSTALL_FAILED: gagal menjalankan ${iface}" >&2
    exit 1
  fi
else
  ${sudo}wg-quick down ${iface} 2>/dev/null || true
  if ! ${sudo}wg-quick up ${iface}; then
    echo "WG_INSTALL_FAILED: gagal menjalankan ${iface}" >&2
    exit 1
  fi
fi

echo "WG_INSTALL_SUCCESS:IFACE=${iface}|SERVER_PUBKEY=$SERVER_PUB"
`.trim();
}

/**
 * Safely apply network stability optimizations (sysctl tuning, BBR if available,
 * idempotent TCP MSS clamping, and optional MTU update) to an existing WireGuard server
 * without touching or removing any [Peer] entries.
 */
export function buildOptimizeWireguardNetworkScript(
  options: WireguardOptimizeOptions,
  useSudo = false,
  sudoPass?: string
): string {
  const iface = assertValidInterface(options.interfaceName);
  const confPath = `/etc/wireguard/${iface}.conf`;
  const { auth, sudo } = buildSudoParts(useSudo, sudoPass);
  const authLine = auth ? `${auth}\n` : '';
  const mtu = normalizeMtu(options.mtu);
  const applySysctl = options.applySysctl !== false;
  const applyMssClamping = options.applyMssClamping !== false;
  const hasIpv6 = Boolean(options.hasIpv6);

  const steps: string[] = ['set -e'];
  if (authLine) steps.push(authLine.trimEnd());

  if (applySysctl) {
    const sysctlMerge = buildSysctlMergeSnippet(sudo, buildSysctlEntries(hasIpv6, true));
    const sysctlFallback = hasIpv6
      ? `${sudo}sysctl -w net.ipv4.ip_forward=1 2>/dev/null || true ; ${sudo}sysctl -w net.ipv6.conf.all.forwarding=1 2>/dev/null || true`
      : `${sudo}sysctl -w net.ipv4.ip_forward=1 2>/dev/null || true`;
    steps.push(
      'echo "=== 1. Menerapkan Tuning Kernel (Sysctl) ==="',
      sysctlMerge,
      buildBbrAppendSnippet(sudo),
      `${sudo}sysctl -e -p /etc/sysctl.d/99-wireguard.conf 2>/dev/null || ${sudo}sysctl -p /etc/sysctl.d/99-wireguard.conf 2>/dev/null || { ${sysctlFallback}; }`,
      `echo "TCP congestion control aktif: $(sysctl -n net.ipv4.tcp_congestion_control 2>/dev/null || echo unknown)"`
    );
  }

  if (applyMssClamping) {
    const mssPostUp = `PostUp = iptables -t mangle -C FORWARD -i ${iface} -p tcp --tcp-flags SYN,RST SYN -j TCPMSS --clamp-mss-to-pmtu 2>/dev/null || iptables -t mangle -A FORWARD -i ${iface} -p tcp --tcp-flags SYN,RST SYN -j TCPMSS --clamp-mss-to-pmtu 2>/dev/null || true; iptables -t mangle -C FORWARD -o ${iface} -p tcp --tcp-flags SYN,RST SYN -j TCPMSS --clamp-mss-to-pmtu 2>/dev/null || iptables -t mangle -A FORWARD -o ${iface} -p tcp --tcp-flags SYN,RST SYN -j TCPMSS --clamp-mss-to-pmtu 2>/dev/null || true`;
    const mssPostDown = `PostDown = iptables -t mangle -D FORWARD -i ${iface} -p tcp --tcp-flags SYN,RST SYN -j TCPMSS --clamp-mss-to-pmtu 2>/dev/null || true; iptables -t mangle -D FORWARD -o ${iface} -p tcp --tcp-flags SYN,RST SYN -j TCPMSS --clamp-mss-to-pmtu 2>/dev/null || true`;
    steps.push(
      'echo "=== 2. Menerapkan TCP MSS Clamping (Idempotent & Persisten) ==="',
      `if command -v iptables >/dev/null 2>&1; then`,
      `  ${sudo}iptables -t mangle -C FORWARD -i ${iface} -p tcp --tcp-flags SYN,RST SYN -j TCPMSS --clamp-mss-to-pmtu 2>/dev/null || ${sudo}iptables -t mangle -A FORWARD -i ${iface} -p tcp --tcp-flags SYN,RST SYN -j TCPMSS --clamp-mss-to-pmtu 2>/dev/null || true`,
      `  ${sudo}iptables -t mangle -C FORWARD -o ${iface} -p tcp --tcp-flags SYN,RST SYN -j TCPMSS --clamp-mss-to-pmtu 2>/dev/null || ${sudo}iptables -t mangle -A FORWARD -o ${iface} -p tcp --tcp-flags SYN,RST SYN -j TCPMSS --clamp-mss-to-pmtu 2>/dev/null || true`,
      '  echo "IPv4 TCPMSS clamping aktif."',
      'fi',
      `if ${sudo}test -f ${confPath} && ! ${sudo}grep -q 'TCPMSS --clamp-mss-to-pmtu' ${confPath} 2>/dev/null; then`,
      `  TMP_MSS="${confPath}.mss.tmp.$$"`,
      `  ${sudo}awk -v pu=${shellQuote(mssPostUp)} -v pd=${shellQuote(mssPostDown)} '{print} !done && /^\\[Interface\\]$/{print pu; print pd; done=1}' ${confPath} | ${sudo}sh -c 'umask 077; cat > "$1"' _ "$TMP_MSS"`,
      `  if ${sudo}grep -q '^\\[Interface\\]' "$TMP_MSS"; then ${sudo}chmod 600 "$TMP_MSS"; ${sudo}mv "$TMP_MSS" ${confPath}; else ${sudo}rm -f "$TMP_MSS"; fi`,
      'fi'
    );
    if (hasIpv6) {
      steps.push(
        `if command -v ip6tables >/dev/null 2>&1; then`,
        `  ${sudo}ip6tables -t mangle -C FORWARD -i ${iface} -p tcp --tcp-flags SYN,RST SYN -j TCPMSS --clamp-mss-to-pmtu 2>/dev/null || ${sudo}ip6tables -t mangle -A FORWARD -i ${iface} -p tcp --tcp-flags SYN,RST SYN -j TCPMSS --clamp-mss-to-pmtu 2>/dev/null || true`,
        `  ${sudo}ip6tables -t mangle -C FORWARD -o ${iface} -p tcp --tcp-flags SYN,RST SYN -j TCPMSS --clamp-mss-to-pmtu 2>/dev/null || ${sudo}ip6tables -t mangle -A FORWARD -o ${iface} -p tcp --tcp-flags SYN,RST SYN -j TCPMSS --clamp-mss-to-pmtu 2>/dev/null || true`,
        '  echo "IPv6 TCPMSS clamping aktif."',
        'fi'
      );
    }
  }

  if (mtu !== undefined) {
    steps.push(
      `echo "=== 3. Memperbarui MTU ${iface} ke ${mtu} ==="`,
      `if ${sudo}test -f ${confPath}; then`,
      `  TMP_CONF="${confPath}.mtu.tmp.$$"`,
      `  ${sudo}awk -v mtu="${mtu}" '`,
      `    {`,
      `      trimmed = $0`,
      `      sub(/^[ \\t]+/, "", trimmed)`,
      `      sub(/[ \\t\\r]+$/, "", trimmed)`,
      `      if (trimmed ~ /^\\[Interface\\]$/) {`,
      `        in_iface = 1`,
      `        wrote_mtu = 0`,
      `        print`,
      `        next`,
      `      }`,
      `      if (trimmed ~ /^\\[Peer\\]$/) {`,
      `        if (in_iface && !wrote_mtu) {`,
      `          print "MTU = " mtu`,
      `          wrote_mtu = 1`,
      `        }`,
      `        in_iface = 0`,
      `        print`,
      `        next`,
      `      }`,
      `      if (in_iface && trimmed ~ /^MTU[ \\t]*=/) {`,
      `        print "MTU = " mtu`,
      `        wrote_mtu = 1`,
      `        next`,
      `      }`,
      `      print`,
      `    }`,
      `    END {`,
      `      if (in_iface && !wrote_mtu) print "MTU = " mtu`,
      `    }`,
      `  ' ${confPath} | ${sudo}sh -c 'umask 077; cat > "$1"' _ "$TMP_CONF"`,
      `  if ${sudo}grep -q '^\\[Interface\\]' "$TMP_CONF"; then`,
      `    ${sudo}chmod 600 "$TMP_CONF"`,
      `    ${sudo}mv "$TMP_CONF" ${confPath}`,
      `  else`,
      `    ${sudo}rm -f "$TMP_CONF"`,
      `    echo "WG_OPTIMIZE_ERROR: hasil konfigurasi tidak valid (tanpa [Interface])" >&2`,
      `    exit 1`,
      `  fi`,
      `fi`,
      `ip link show dev ${iface} >/dev/null 2>&1 && ${sudo}ip link set dev ${iface} mtu ${mtu} || true`
    );
  }

  if (options.isolateClients === true) {
    const isoPostUp = `PostUp = iptables -C FORWARD -i ${iface} -o ${iface} -j DROP 2>/dev/null || iptables -I FORWARD 1 -i ${iface} -o ${iface} -j DROP 2>/dev/null || true`;
    const isoPostDown = `PostDown = iptables -D FORWARD -i ${iface} -o ${iface} -j DROP 2>/dev/null || true`;
    steps.push(
      `echo "=== Mengaktifkan Isolasi Antar Client (${iface}) ==="`,
      `if command -v iptables >/dev/null 2>&1; then`,
      `  ${sudo}iptables -C FORWARD -i ${iface} -o ${iface} -j DROP 2>/dev/null || ${sudo}iptables -I FORWARD 1 -i ${iface} -o ${iface} -j DROP 2>/dev/null || true`,
      '  echo "Isolasi antar client IPv4 aktif (DROP)."',
      'fi',
      `if ${sudo}test -f ${confPath} && ! ${sudo}grep -q -- "-i ${iface} -o ${iface} -j DROP" ${confPath} 2>/dev/null; then`,
      `  TMP_ISO="${confPath}.iso.tmp.$$"`,
      `  ${sudo}awk -v pu=${shellQuote(isoPostUp)} -v pd=${shellQuote(isoPostDown)} '{print} !done && /^\\[Interface\\]$/{print pu; print pd; done=1}' ${confPath} | ${sudo}sh -c 'umask 077; cat > "$1"' _ "$TMP_ISO"`,
      `  if ${sudo}grep -q '^\\[Interface\\]' "$TMP_ISO"; then ${sudo}chmod 600 "$TMP_ISO"; ${sudo}mv "$TMP_ISO" ${confPath}; else ${sudo}rm -f "$TMP_ISO"; fi`,
      'fi'
    );
    if (hasIpv6) {
      steps.push(
        `if command -v ip6tables >/dev/null 2>&1; then`,
        `  ${sudo}ip6tables -C FORWARD -i ${iface} -o ${iface} -j DROP 2>/dev/null || ${sudo}ip6tables -I FORWARD 1 -i ${iface} -o ${iface} -j DROP 2>/dev/null || true`,
        '  echo "Isolasi antar client IPv6 aktif (DROP)."',
        'fi'
      );
    }
  } else if (options.isolateClients === false) {
    steps.push(
      `echo "=== Menonaktifkan Isolasi Antar Client (${iface}) ==="`,
      `if command -v iptables >/dev/null 2>&1; then`,
      `  while ${sudo}iptables -C FORWARD -i ${iface} -o ${iface} -j DROP 2>/dev/null; do ${sudo}iptables -D FORWARD -i ${iface} -o ${iface} -j DROP 2>/dev/null || break; done`,
      '  echo "Isolasi antar client IPv4 dimatikan (peer boleh saling berkomunikasi)."',
      'fi',
      `if ${sudo}test -f ${confPath}; then`,
      `  TMP_ISO="${confPath}.iso.tmp.$$"`,
      `  ${sudo}grep -vE "^(PostUp|PostDown)[[:space:]]*=[[:space:]]*ip6?tables[[:space:]]+(-C FORWARD -i ${iface} -o ${iface} -j DROP|-I FORWARD 1 -i ${iface} -o ${iface} -j DROP|-D FORWARD -i ${iface} -o ${iface} -j DROP)" ${confPath} | ${sudo}sh -c 'umask 077; cat > "$1"' _ "$TMP_ISO"`,
      `  if ${sudo}grep -q '^\\[Interface\\]' "$TMP_ISO"; then ${sudo}chmod 600 "$TMP_ISO"; ${sudo}mv "$TMP_ISO" ${confPath}; else ${sudo}rm -f "$TMP_ISO"; fi`,
      'fi'
    );
    if (hasIpv6) {
      steps.push(
        `if command -v ip6tables >/dev/null 2>&1; then`,
        `  while ${sudo}ip6tables -C FORWARD -i ${iface} -o ${iface} -j DROP 2>/dev/null; do ${sudo}ip6tables -D FORWARD -i ${iface} -o ${iface} -j DROP 2>/dev/null || break; done`,
        '  echo "Isolasi antar client IPv6 dimatikan."',
        'fi'
      );
    }
  }

  steps.push(`echo "WG_OPTIMIZE_SUCCESS:IFACE=${iface}${mtu !== undefined ? `|MTU=${mtu}` : ''}"`);
  return steps.join('\n');
}

/**
 * Command to add a new user / peer
 */
export function buildAddPeerCommand(
  opts: WireguardAddPeerOptions,
  useSudo = false,
  sudoPass?: string
): string {
  const iface = assertValidInterface(opts.interfaceName);
  const confPath = `/etc/wireguard/${iface}.conf`;
  const { auth, sudo } = buildSudoParts(useSudo, sudoPass);
  const authLine = auth ? `${auth}\n` : '';
  const safeName = opts.name.replace(/[^a-zA-Z0-9_-]/g, '_') || 'user';
  const clientIp = opts.clientIp
    .split(',')
    .map(part => part.trim())
    .filter(Boolean)
    .map(part => (part.includes('/') ? part : (part.includes(':') ? `${part}/128` : `${part}/32`)))
    .join(', ');
  const clientIpForWgSet = clientIp.replace(/\s*,\s*/g, ',');

  if (!isValidWgCidr(clientIp)) {
    throw new Error(`Invalid client IP CIDR: ${clientIp}`);
  }
  if (opts.clientPrivateKey && !isValidWgPublicKey(opts.clientPrivateKey)) {
    throw new Error('Invalid client private key format');
  }
  if (opts.clientPublicKey && !isValidWgPublicKey(opts.clientPublicKey)) {
    throw new Error('Invalid client public key format');
  }
  if (opts.presharedKey && !isValidWgPublicKey(opts.presharedKey)) {
    throw new Error('Invalid client preshared key format');
  }

  const usePsk = opts.usePresharedKey !== false || Boolean(opts.presharedKey);
  const privParam = opts.clientPrivateKey ? `C_PRIV=${shellQuote(opts.clientPrivateKey)}` : 'C_PRIV=$(wg genkey)';
  const pubParam = opts.clientPublicKey ? `C_PUB=${shellQuote(opts.clientPublicKey)}` : 'C_PUB=$(printf "%s" "$C_PRIV" | wg pubkey)';
  const pskParam = usePsk
    ? (opts.presharedKey ? `C_PSK=${shellQuote(opts.presharedKey)}\n` : 'C_PSK=$(wg genpsk)\n')
    : '';
  const pskConfLine = usePsk ? 'PresharedKey = CLIENT_PSK_PLACEHOLDER\n' : '';
  const pskSedLine = usePsk
    ? `${sudo}sed -i "s|CLIENT_PSK_PLACEHOLDER|$C_PSK|g" ${confPath}\n`
    : '';
  const wgSetLine = usePsk
    ? `if ip link show dev ${iface} >/dev/null 2>&1; then
  PSK_TMP=$(mktemp)
  trap 'rm -f "$PSK_TMP"' EXIT
  umask 077
  printf '%s\\n' "$C_PSK" > "$PSK_TMP"
  ${sudo}wg set ${iface} peer "$C_PUB" preshared-key "$PSK_TMP" allowed-ips ${shellQuote(clientIpForWgSet)}
  rm -f "$PSK_TMP"
fi`
    : `if ip link show dev ${iface} >/dev/null 2>&1; then
  ${sudo}wg set ${iface} peer "$C_PUB" allowed-ips ${shellQuote(clientIpForWgSet)}
fi`;
  const pskOutputPart = usePsk ? '|PSK=$C_PSK' : '';

  return `
set -e
umask 077
${authLine}${privParam}
${pubParam}
${pskParam}
# Tambahkan peer ke file konfigurasi
cat << 'EOF' | ${sudo}tee -a ${confPath} >/dev/null

### Client: ${safeName}
[Peer]
PublicKey = CLIENT_PUB_PLACEHOLDER
${pskConfLine}AllowedIPs = ${clientIp}
EOF

${sudo}sed -i "s|CLIENT_PUB_PLACEHOLDER|$C_PUB|g" ${confPath}
${pskSedLine}${sudo}chmod 600 ${confPath}

# Daftarkan langsung ke interface aktif
${wgSetLine}

echo "WG_ADD_PEER_SUCCESS:NAME=${safeName}|PRIV=$C_PRIV|PUB=$C_PUB${pskOutputPart}|IP=${clientIp}"
`.trim();
}

/**
 * Parse output from buildAddPeerCommand
 */
export function parseAddPeerOutput(output: string): {
  name: string;
  clientPrivateKey: string;
  clientPublicKey: string;
  presharedKey?: string;
  clientIp: string;
} | null {
  const line = output.split('\n').find(l => l.includes('WG_ADD_PEER_SUCCESS:'));
  if (!line) return null;

  const raw = line.replace('WG_ADD_PEER_SUCCESS:', '').trim();
  const parts = raw.split('|');
  const result: Record<string, string> = {};

  for (const p of parts) {
    const eqIdx = p.indexOf('=');
    if (eqIdx > 0) {
      result[p.slice(0, eqIdx).trim()] = p.slice(eqIdx + 1).trim();
    }
  }

  if (result.PUB && result.IP) {
    return {
      name: result.NAME || 'user',
      clientPrivateKey: result.PRIV || '',
      clientPublicKey: result.PUB,
      ...(result.PSK ? { presharedKey: result.PSK } : {}),
      clientIp: result.IP,
    };
  }

  return null;
}

/**
 * Command to delete a peer from wireguard runtime and /etc/wireguard/wg0.conf
 */
export function buildDeletePeerCommand(
  publicKey: string,
  clientName?: string,
  useSudo = false,
  sudoPass?: string,
  interfaceName = 'wg0'
): string {
  const iface = assertValidInterface(interfaceName);
  const confPath = `/etc/wireguard/${iface}.conf`;
  const { auth, sudo } = buildSudoParts(useSudo, sudoPass);
  const authLine = auth ? `${auth}\n` : '';
  const cleanKey = publicKey.trim();
  if (!isValidWgPublicKey(cleanKey)) {
    throw new Error('Invalid WireGuard public key format');
  }
  const cleanName = clientName ? clientName.replace(/[^a-zA-Z0-9_\-]/g, '') : '';
  const quotedKey = shellQuote(cleanKey);

  // Parse [Interface] / [Peer] sections strictly and remove ONLY the [Peer] block whose PublicKey matches exactly.
  return `
set -e
${authLine}# Hapus peer dari interface runtime
${sudo}wg set ${iface} peer ${quotedKey} remove 2>/dev/null || true

TMP_CONF="${confPath}.tmp.$$"
${sudo}awk -v key=${quotedKey} '
  function flush_block() {
    if (in_peer && match_key) {
      pending_comments = ""
      block = ""
      in_peer = 0
      match_key = 0
      return
    }
    if (pending_comments != "") printf "%s", pending_comments
    if (block != "") printf "%s", block
    pending_comments = ""
    block = ""
    in_peer = 0
    match_key = 0
  }
  function flush_disabled(    n, i, line, trimmed, pk) {
    n = split(dblock, arr, "\\n")
    pk = ""
    for (i = 1; i <= n; i++) {
      if (i == n && arr[i] == "") continue
      line = arr[i]
      sub(/^[ \\t]*#[ \\t]?/, "", line)
      trimmed = line; sub(/^[ \\t]+/, "", trimmed); sub(/[ \\t\\r]+$/, "", trimmed)
      if (trimmed ~ /^PublicKey[ \\t]*=/) {
        val = trimmed; sub(/^PublicKey[ \\t]*=[ \\t]*/, "", val); sub(/[ \\t]+$/, "", val)
        if (val == key) pk = val
      }
    }
    if (pk == key) {
      pending_comments = ""
    } else {
      if (pending_comments != "") printf "%s", pending_comments
      printf "# WG_DISABLED_BEGIN\\n%s# WG_DISABLED_END\\n", dblock
      pending_comments = ""
    }
    dblock = ""
    in_disabled = 0
  }
  {
    trimmed = $0
    sub(/^[ \\t]+/, "", trimmed)
    sub(/[ \\t\\r]+$/, "", trimmed)
    if (trimmed == "# WG_DISABLED_BEGIN") {
      if (in_peer) {
        flush_block()
        pending_comments = next_comments
        next_comments = ""
      }
      in_disabled = 1
      dblock = ""
      next
    }
    if (trimmed == "# WG_DISABLED_END" && in_disabled) {
      flush_disabled()
      next
    }
    if (in_disabled) {
      dblock = dblock $0 "\\n"
      next
    }
    if (trimmed ~ /^\\[Peer\\]$/) {
      if (in_peer) {
        flush_block()
        pending_comments = next_comments
        next_comments = ""
      }
      in_peer = 1
      block = $0 "\\n"
      match_key = 0
      next
    }
    if (trimmed ~ /^\\[Interface\\]$/) {
      if (in_peer) {
        flush_block()
        if (next_comments != "") { printf "%s", next_comments; next_comments = "" }
      }
      if (pending_comments != "") { printf "%s", pending_comments; pending_comments = "" }
      print
      next
    }
    if (in_peer) {
      if (trimmed ~ /^#/ || trimmed == "") {
        next_comments = next_comments $0 "\\n"
        next
      }
      if (next_comments != "") {
        block = block next_comments
        next_comments = ""
      }
      block = block $0 "\\n"
      if (trimmed ~ /^PublicKey[ \\t]*=/) {
        val = trimmed
        sub(/^PublicKey[ \\t]*=[ \\t]*/, "", val)
        sub(/[ \\t]+$/, "", val)
        if (val == key) match_key = 1
      }
      next
    }
    if (trimmed ~ /^#/) {
      pending_comments = pending_comments $0 "\\n"
      next
    }
    if (pending_comments != "") {
      printf "%s", pending_comments
      pending_comments = ""
    }
    print
  }
  END {
    if (in_disabled) {
      flush_disabled()
    } else if (in_peer) {
      flush_block()
      if (next_comments != "") printf "%s", next_comments
    }
    if (pending_comments != "") printf "%s", pending_comments
  }
' ${confPath} | ${sudo}sh -c 'umask 077; cat > "$1"' _ "$TMP_CONF"

# Safety guard: only overwrite config if temp file still contains [Interface]
if ${sudo}grep -q '^\\[Interface\\]' "$TMP_CONF"; then
  ${sudo}chmod 600 "$TMP_CONF"
  ${sudo}mv "$TMP_CONF" ${confPath}
else
  ${sudo}rm -f "$TMP_CONF"
  echo "WG_DELETE_PEER_ERROR: hasil konfigurasi tidak valid (tanpa [Interface])" >&2
  exit 1
fi

# Jika ada file client .conf di /root, /home, atau /etc/wireguard/clients, bersihkan juga
# (jangan pernah menghapus file konfigurasi interface server di /etc/wireguard/<iface>.conf)
if [ -n ${shellQuote(cleanName)} ]; then
  ${sudo}rm -f "/root/${cleanName}.conf" "/etc/wireguard/clients/${cleanName}.conf" 2>/dev/null || true
  if [ ${shellQuote(cleanName)} != ${shellQuote(iface)} ] && ${sudo}test -f "/etc/wireguard/${cleanName}.conf" && ! ${sudo}grep -qE '^[[:space:]]*ListenPort[[:space:]]*=' "/etc/wireguard/${cleanName}.conf" 2>/dev/null; then
    ${sudo}rm -f "/etc/wireguard/${cleanName}.conf" 2>/dev/null || true
  fi
  ${sudo}find /home -maxdepth 2 -type f -name ${shellQuote(`${cleanName}.conf`)} -delete 2>/dev/null || true
fi
echo "WG_DELETE_PEER_SUCCESS"
`.trim();
}

/**
 * Command to control WireGuard service (start, stop, restart)
 */
export function buildServiceControlCommand(
  action: 'start' | 'stop' | 'restart',
  useSudo = false,
  sudoPass?: string,
  interfaceName = 'wg0'
): string {
  const iface = assertValidInterface(interfaceName);
  const { auth, sudo } = buildSudoParts(useSudo, sudoPass);
  const authPrefix = auth ? `${auth} ; ` : '';
  if (action === 'stop') {
    return `${authPrefix}if ${sudo}systemctl stop wg-quick@${iface} 2>/dev/null || ${sudo}wg-quick down ${iface}; then echo "WG_STOPPED"; else echo "WG_CONTROL_ERROR: gagal menghentikan ${iface}" >&2; exit 1; fi`;
  }
  if (action === 'start') {
    return `${authPrefix}if ${sudo}systemctl start wg-quick@${iface} 2>/dev/null || ${sudo}wg-quick up ${iface}; then echo "WG_STARTED"; else echo "WG_CONTROL_ERROR: gagal menjalankan ${iface}" >&2; exit 1; fi`;
  }
  return `${authPrefix}if ${sudo}systemctl restart wg-quick@${iface} 2>/dev/null || (${sudo}wg-quick down ${iface} 2>/dev/null || true ; ${sudo}wg-quick up ${iface}); then echo "WG_RESTARTED"; else echo "WG_CONTROL_ERROR: gagal me-restart ${iface}" >&2; exit 1; fi`;
}

/**
 * Command to remove a WireGuard interface configuration.
 * Only deletes /etc/sysctl.d/99-wireguard.conf if no other interface configs remain.
 */
export function buildUninstallWireguardScript(
  useSudo = false,
  sudoPass?: string,
  interfaceName = 'wg0'
): string {
  const iface = assertValidInterface(interfaceName);
  const confPath = `/etc/wireguard/${iface}.conf`;
  const { auth, sudo } = buildSudoParts(useSudo, sudoPass);
  const authPrefix = auth ? `${auth} ; ` : '';
  const cleanupSysctl = `if _WG_REM=$(${sudo}find /etc/wireguard -maxdepth 1 -type f -name '*.conf' 2>/dev/null) && [ -z "$_WG_REM" ]; then ${sudo}rm -f /etc/sysctl.d/99-wireguard.conf; fi`;
  return `${authPrefix}${sudo}systemctl stop wg-quick@${iface} 2>/dev/null || ${sudo}wg-quick down ${iface} 2>/dev/null || true ; ${sudo}systemctl disable wg-quick@${iface} 2>/dev/null || true ; if ${sudo}rm -f ${confPath}; then ${cleanupSysctl} ; echo "WG_UNINSTALLED_OK"; else echo "WG_UNINSTALL_ERROR: gagal menghapus ${confPath}" >&2; exit 1; fi`;
}

/**
 * Command to fetch WireGuard systemd journal and kernel logs
 */
export function buildWireguardLogsCommand(
  lines = 100,
  useSudo = false,
  sudoPass?: string,
  interfaceName = 'wg0'
): string {
  const iface = assertValidInterface(interfaceName);
  const { auth, sudo } = buildSudoParts(useSudo, sudoPass);
  const safeLines = Math.max(1, Math.min(2000, Math.floor(Number(lines) || 100)));
  return [
    auth,
    `echo "=== SYSTEMD JOURNAL (wg-quick@${iface}) ==="`,
    `${sudo}journalctl -u wg-quick@${iface} -n ${safeLines} --no-pager 2>/dev/null || echo "(Tidak ada journal systemd)"`,
    'echo ""',
    'echo "=== KERNEL DMESG (WireGuard) ==="',
    `${sudo}dmesg -T 2>/dev/null | grep -i wireguard | tail -n 50 || ${sudo}dmesg 2>/dev/null | grep -i wireguard | tail -n 50 || echo "(Tidak ada log dmesg)"`,
    'echo ""',
    `echo "=== RUNTIME DUMP (wg show ${iface}) ==="`,
    `${sudo}wg show ${iface} 2>/dev/null || echo "(Interface ${iface} tidak aktif)"`,
  ].filter(Boolean).join(' ; ');
}

/**
 * Command to fetch real-time activity and kernel logs for a specific peer
 */
export function buildPeerLogsCommand(
  publicKey: string,
  useSudo = false,
  sudoPass?: string,
  listenPort = 51820,
  interfaceName = 'wg0'
): string {
  const iface = assertValidInterface(interfaceName);
  const { auth, sudo } = buildSudoParts(useSudo, sudoPass);
  const cleanKey = publicKey.trim();
  if (!isValidWgPublicKey(cleanKey)) {
    throw new Error('Invalid WireGuard public key format');
  }
  const safePort = isValidPortNumber(listenPort) ? Number(listenPort) : 51820;
  const shortKey = cleanKey.slice(0, 10);
  const quotedKey = shellQuote(cleanKey);
  const quotedShort = shellQuote(shortKey);
  return [
    auth,
    `echo "=== STATUS RUNTIME PEER (wg show ${iface}) ==="`,
    `${sudo}wg show ${iface} 2>/dev/null | grep -A 7 -F -- ${quotedKey} || echo "(Peer belum pernah mengirim handshake/traffic)"`,
    'echo ""',
    'echo "=== LOG KERNEL / DMESG TERKAIT KEY INI ==="',
    `(${sudo}dmesg -T 2>/dev/null || ${sudo}dmesg 2>/dev/null) | grep -i -F -- ${quotedShort} | tail -n 30 || echo "(Tidak ada log kernel dmesg spesifik key ini)"`,
    'echo ""',
    'echo "=== STATISTIK TRANSFER PACKET (IP ROUTE / CONNTRACK) ==="',
    `(${sudo}conntrack -L -p udp --dport ${safePort} 2>/dev/null || ${sudo}ss -u -a -p 2>/dev/null | grep -F ":${safePort}") | tail -n 10 || echo "(Koneksi UDP aktif tidak terdeteksi di conntrack)"`,
  ].filter(Boolean).join(' ; ');
}

/**
 * Enable dynamic debug for in-depth packet/handshake logging in dmesg
 */
export function buildEnableDynamicDebugCommand(useSudo = false, sudoPass?: string): string {
  const { auth, sudo } = buildSudoParts(useSudo, sudoPass);
  const authPrefix = auth ? `${auth} ; ` : '';
  return `${authPrefix}echo "module wireguard +p" | ${sudo}tee /sys/kernel/debug/dynamic_debug/control 2>/dev/null || true ; echo "DYNAMIC_DEBUG_OK"`;
}

/**
 * Command to follow live log stream for WireGuard service
 */
export function buildWireguardLiveStreamCommand(
  useSudo = false,
  sudoPass?: string,
  interfaceName = 'wg0'
): string {
  const iface = assertValidInterface(interfaceName);
  const { auth, sudo } = buildSudoParts(useSudo, sudoPass);
  const authPrefix = auth ? `${auth} ; ` : '';
  return `${authPrefix}${sudo}journalctl -fu wg-quick@${iface} -n 50 --no-pager`;
}

/**
 * Command to find and print an existing client .conf file on the server.
 * Avoids `find -exec` exit code 0 swallowing subsequent fallback paths.
 */
export function buildResolvePeerConfigCommand(
  name: string,
  useSudo = false,
  sudoPass?: string
): string {
  if (!name || !isValidPeerName(name)) {
    throw new Error(`Invalid WireGuard peer name: ${name}`);
  }
  const { auth, sudo } = buildSudoParts(useSudo, sudoPass);
  const authPrefix = auth ? `${auth} ; ` : '';
  const qRoot = shellQuote(`/root/${name}.conf`);
  const qClients = shellQuote(`/etc/wireguard/clients/${name}.conf`);
  const qEtc = shellQuote(`/etc/wireguard/${name}.conf`);
  const qFile = shellQuote(`${name}.conf`);

  return `${authPrefix}for f in ${qRoot} ${qClients} ${qEtc} /home/*/${qFile}; do if ${sudo}test -f "$f" 2>/dev/null; then ${sudo}cat -- "$f" 2>/dev/null && break; fi; done`;
}

/**
 * Command to follow live kernel packet/handshake events for a specific peer
 */
export function buildPeerLiveStreamCommand(
  publicKey: string,
  useSudo = false,
  sudoPass?: string,
  interfaceName = 'wg0'
): string {
  const iface = assertValidInterface(interfaceName);
  const cleanKey = publicKey.trim();
  if (!isValidWgPublicKey(cleanKey)) {
    throw new Error('Invalid WireGuard public key format');
  }
  const { auth, sudo } = buildSudoParts(useSudo, sudoPass);

  const quotedKey = shellQuote(cleanKey);

  return `
${auth}
# Enable dynamic debug if available
echo "module wireguard +p" | ${sudo}tee /sys/kernel/debug/dynamic_debug/control >/dev/null 2>&1 || true

# Live stream: Update peer runtime activity (handshake, bytes Rx/Tx, endpoint) continuously
while true; do
  echo "--- [LIVE $(date +'%T')] ---"
  ${sudo}wg show ${iface} 2>/dev/null | grep -A 5 -F -- ${quotedKey} || echo "(Menunggu traffic peer...)"
  sleep 2
done
`.trim();
}

function normalizeAllowedIpsList(value: string): { display: string; wgSet: string } {
  const display = value
    .split(',')
    .map(part => part.trim())
    .filter(Boolean)
    .map(part => (part.includes('/') ? part : (part.includes(':') ? `${part}/128` : `${part}/32`)))
    .join(', ');
  if (!display || !isValidWgCidr(display)) {
    throw new Error(`Invalid WireGuard AllowedIPs CIDR: ${value}`);
  }
  return { display, wgSet: display.replace(/\s*,\s*/g, ',') };
}

/**
 * Disable (pause) or re-enable (resume) a peer without deleting it from /etc/wireguard/<iface>.conf.
 * Disabled peers are wrapped in `# WG_DISABLED_BEGIN` / `# WG_DISABLED_END` with each line commented out.
 */
export function buildTogglePeerEnabledCommand(
  publicKey: string,
  enabled: boolean,
  useSudo = false,
  sudoPass?: string,
  interfaceName = 'wg0'
): string {
  const iface = assertValidInterface(interfaceName);
  const confPath = `/etc/wireguard/${iface}.conf`;
  const cleanKey = publicKey.trim();
  if (!isValidWgPublicKey(cleanKey)) {
    throw new Error('Invalid WireGuard public key format');
  }
  const { auth, sudo } = buildSudoParts(useSudo, sudoPass);
  const authLine = auth ? `${auth}\n` : '';
  const qKey = shellQuote(cleanKey);

  if (!enabled) {
    return `
set -e
${authLine}${sudo}wg set ${iface} peer ${qKey} remove 2>/dev/null || true

TMP_CONF="${confPath}.toggle.tmp.$$"
${sudo}awk -v key=${qKey} '
  function comment_block(raw,    n, i, out) {
    n = split(raw, arr, "\\n")
    out = "# WG_DISABLED_BEGIN\\n"
    for (i = 1; i <= n; i++) {
      if (i == n && arr[i] == "") continue
      out = out "# " arr[i] "\\n"
    }
    out = out "# WG_DISABLED_END\\n"
    return out
  }
  function flush_peer() {
    if (!in_peer) return
    if (match_key) {
      printf "%s", comment_block(block)
      found = 1
    } else {
      printf "%s", block
    }
    if (next_comments != "") {
      printf "%s", next_comments
      next_comments = ""
    }
    block = ""
    in_peer = 0
    match_key = 0
  }
  {
    trimmed = $0
    sub(/^[ \\t]+/, "", trimmed)
    sub(/[ \\t\\r]+$/, "", trimmed)
    if (trimmed == "# WG_DISABLED_BEGIN") {
      flush_peer()
      in_disabled = 1
      print
      next
    }
    if (trimmed == "# WG_DISABLED_END") {
      in_disabled = 0
      print
      next
    }
    if (!in_disabled && trimmed ~ /^\\[Peer\\]$/) {
      flush_peer()
      in_peer = 1
      block = $0 "\\n"
      next
    }
    if (!in_disabled && trimmed ~ /^\\[Interface\\]$/) {
      flush_peer()
      print
      next
    }
    if (in_peer) {
      if (trimmed ~ /^#/ || trimmed == "") {
        next_comments = next_comments $0 "\\n"
        next
      }
      if (next_comments != "") {
        block = block next_comments
        next_comments = ""
      }
      block = block $0 "\\n"
      if (trimmed ~ /^PublicKey[ \\t]*=/) {
        val = trimmed
        sub(/^PublicKey[ \\t]*=[ \\t]*/, "", val)
        sub(/[ \\t]+$/, "", val)
        if (val == key) match_key = 1
      }
      next
    }
    print
  }
  END { flush_peer() }
' ${confPath} | ${sudo}sh -c 'umask 077; cat > "$1"' _ "$TMP_CONF"

if ${sudo}grep -q '^\\[Interface\\]' "$TMP_CONF"; then
  ${sudo}chmod 600 "$TMP_CONF"
  ${sudo}mv "$TMP_CONF" ${confPath}
else
  ${sudo}rm -f "$TMP_CONF"
  echo "WG_TOGGLE_PEER_ERROR: hasil konfigurasi tidak valid" >&2
  exit 1
fi
echo "WG_PEER_DISABLED"
`.trim();
  }

  return `
set -e
${authLine}TMP_CONF="${confPath}.toggle.tmp.$$"
META_TMP=$(mktemp)
trap 'rm -f "$META_TMP" "$PSK_TMP"' EXIT
PSK_TMP=""

${sudo}awk -v key=${qKey} -v meta="$META_TMP" '
  function uncomment_line(s) {
    sub(/^[ \\t]*#[ \\t]?/, "", s)
    return s
  }
  function flush_disabled(    n, i, line, trimmed, pk, psk, aips, out) {
    if (!in_disabled) return
    n = split(dblock, arr, "\\n")
    out = ""
    pk = ""; psk = ""; aips = ""
    for (i = 1; i <= n; i++) {
      if (i == n && arr[i] == "") continue
      line = uncomment_line(arr[i])
      trimmed = line
      sub(/^[ \\t]+/, "", trimmed)
      sub(/[ \\t\\r]+$/, "", trimmed)
      if (trimmed ~ /^PublicKey[ \\t]*=/) {
        pk = trimmed; sub(/^PublicKey[ \\t]*=[ \\t]*/, "", pk); sub(/[ \\t]+$/, "", pk)
      } else if (trimmed ~ /^PresharedKey[ \\t]*=/) {
        psk = trimmed; sub(/^PresharedKey[ \\t]*=[ \\t]*/, "", psk); sub(/[ \\t]+$/, "", psk)
      } else if (trimmed ~ /^AllowedIPs[ \\t]*=/) {
        aips = trimmed; sub(/^AllowedIPs[ \\t]*=[ \\t]*/, "", aips); sub(/[ \\t]+$/, "", aips)
      }
      out = out line "\\n"
    }
    if (pk == key) {
      printf "%s", out
      print psk > meta
      print aips >> meta
    } else {
      printf "# WG_DISABLED_BEGIN\\n%s# WG_DISABLED_END\\n", dblock
    }
    dblock = ""
    in_disabled = 0
  }
  {
    trimmed = $0
    sub(/^[ \\t]+/, "", trimmed)
    sub(/[ \\t\\r]+$/, "", trimmed)
    if (trimmed == "# WG_DISABLED_BEGIN") {
      in_disabled = 1
      dblock = ""
      next
    }
    if (trimmed == "# WG_DISABLED_END" && in_disabled) {
      flush_disabled()
      next
    }
    if (in_disabled) {
      dblock = dblock $0 "\\n"
      next
    }
    print
  }
  END { if (in_disabled) flush_disabled() }
' ${confPath} | ${sudo}sh -c 'umask 077; cat > "$1"' _ "$TMP_CONF"

if ${sudo}grep -q '^\\[Interface\\]' "$TMP_CONF"; then
  ${sudo}chmod 600 "$TMP_CONF"
  ${sudo}mv "$TMP_CONF" ${confPath}
else
  ${sudo}rm -f "$TMP_CONF"
  echo "WG_TOGGLE_PEER_ERROR: hasil konfigurasi tidak valid" >&2
  exit 1
fi

if [ -s "$META_TMP" ]; then
  P_PSK=$(sed -n '1p' "$META_TMP" | tr -d '\\r')
  P_IPS=$(sed -n '2p' "$META_TMP" | tr -d '\\r' | tr -d ' ')
  if [ -n "$P_IPS" ]; then
    if [ -n "$P_PSK" ] && [ "$P_PSK" != "(hidden)" ]; then
      PSK_TMP=$(mktemp)
      umask 077
      printf '%s\\n' "$P_PSK" > "$PSK_TMP"
      ${sudo}wg set ${iface} peer ${qKey} preshared-key "$PSK_TMP" allowed-ips "$P_IPS" 2>/dev/null || true
    else
      ${sudo}wg set ${iface} peer ${qKey} allowed-ips "$P_IPS" 2>/dev/null || true
    fi
  fi
fi
echo "WG_PEER_ENABLED"
`.trim();
}

/**
 * Edit an existing peer's display name and AllowedIPs in-place (works for both active and disabled peers).
 */
export function buildUpdatePeerCommand(
  opts: {
    interfaceName?: string;
    publicKey: string;
    name: string;
    allowedIps: string;
    isDisabled?: boolean;
  },
  useSudo = false,
  sudoPass?: string
): string {
  const iface = assertValidInterface(opts.interfaceName);
  const confPath = `/etc/wireguard/${iface}.conf`;
  const cleanKey = opts.publicKey.trim();
  if (!isValidWgPublicKey(cleanKey)) {
    throw new Error('Invalid WireGuard public key format');
  }
  const safeName = opts.name.replace(/[^a-zA-Z0-9_.\-]/g, '_') || 'user';
  const { display: allowedDisplay, wgSet: allowedWgSet } = normalizeAllowedIpsList(opts.allowedIps);
  const { auth, sudo } = buildSudoParts(useSudo, sudoPass);
  const authLine = auth ? `${auth}\n` : '';
  const qKey = shellQuote(cleanKey);
  const qName = shellQuote(safeName);
  const qAllowed = shellQuote(allowedDisplay);
  const runtimeUpdate = opts.isDisabled
    ? ''
    : `${sudo}wg set ${iface} peer ${qKey} allowed-ips ${shellQuote(allowedWgSet)} 2>/dev/null || true\n`;

  return `
set -e
${authLine}TMP_CONF="${confPath}.edit.tmp.$$"
${sudo}awk -v key=${qKey} -v newname=${qName} -v newips=${qAllowed} '
  function flush_block(is_dis,    n, i, line, trimmed, match_key, has_aips, out, pref) {
    n = split(block, arr, "\\n")
    match_key = 0
    has_aips = 0
    for (i = 1; i <= n; i++) {
      if (i == n && arr[i] == "") continue
      line = arr[i]
      if (is_dis) sub(/^[ \\t]*#[ \\t]?/, "", line)
      trimmed = line; sub(/^[ \\t]+/, "", trimmed); sub(/[ \\t\\r]+$/, "", trimmed)
      if (trimmed ~ /^PublicKey[ \\t]*=/) {
        val = trimmed; sub(/^PublicKey[ \\t]*=[ \\t]*/, "", val); sub(/[ \\t]+$/, "", val)
        if (val == key) match_key = 1
      }
      if (trimmed ~ /^AllowedIPs[ \\t]*=/) has_aips = 1
    }
    if (match_key) {
      printf "### Client: %s\\n", newname
      if (is_dis) print "# WG_DISABLED_BEGIN"
      pref = is_dis ? "# " : ""
      for (i = 1; i <= n; i++) {
        if (i == n && arr[i] == "") continue
        line = arr[i]
        if (is_dis) sub(/^[ \\t]*#[ \\t]?/, "", line)
        trimmed = line; sub(/^[ \\t]+/, "", trimmed); sub(/[ \\t\\r]+$/, "", trimmed)
        if (trimmed ~ /^AllowedIPs[ \\t]*=/) {
          print pref "AllowedIPs = " newips
        } else {
          print pref line
        }
      }
      if (!has_aips) print pref "AllowedIPs = " newips
      if (is_dis) print "# WG_DISABLED_END"
    } else {
      if (pending_comments != "") printf "%s", pending_comments
      if (is_dis) print "# WG_DISABLED_BEGIN"
      printf "%s", block
      if (is_dis) print "# WG_DISABLED_END"
    }
    pending_comments = ""
    block = ""
  }
  {
    trimmed = $0; sub(/^[ \\t]+/, "", trimmed); sub(/[ \\t\\r]+$/, "", trimmed)
    if (trimmed == "# WG_DISABLED_BEGIN") {
      if (in_peer) {
        flush_block(0)
        pending_comments = next_comments
        next_comments = ""
        in_peer = 0
      }
      in_disabled = 1
      block = ""
      next
    }
    if (trimmed == "# WG_DISABLED_END" && in_disabled) {
      flush_block(1)
      in_disabled = 0
      next
    }
    if (in_disabled) {
      block = block $0 "\\n"
      next
    }
    if (trimmed ~ /^\\[Peer\\]$/) {
      if (in_peer) {
        flush_block(0)
        pending_comments = next_comments
        next_comments = ""
      }
      in_peer = 1
      block = $0 "\\n"
      next
    }
    if (trimmed ~ /^\\[Interface\\]$/) {
      if (in_peer) {
        flush_block(0)
        if (next_comments != "") { printf "%s", next_comments; next_comments = "" }
        in_peer = 0
      }
      if (pending_comments != "") { printf "%s", pending_comments; pending_comments = "" }
      print
      next
    }
    if (in_peer) {
      if (trimmed ~ /^#/ || trimmed == "") {
        next_comments = next_comments $0 "\\n"
        next
      }
      if (next_comments != "") {
        block = block next_comments
        next_comments = ""
      }
      block = block $0 "\\n"
      next
    }
    if (trimmed ~ /^#/) {
      pending_comments = pending_comments $0 "\\n"
      next
    }
    if (pending_comments != "") { printf "%s", pending_comments; pending_comments = "" }
    print
  }
  END {
    if (in_disabled) flush_block(1)
    else if (in_peer) {
      flush_block(0)
      if (next_comments != "") printf "%s", next_comments
    }
    if (pending_comments != "") printf "%s", pending_comments
  }
' ${confPath} | ${sudo}sh -c 'umask 077; cat > "$1"' _ "$TMP_CONF"

if ${sudo}grep -q '^\\[Interface\\]' "$TMP_CONF"; then
  ${sudo}chmod 600 "$TMP_CONF"
  ${sudo}mv "$TMP_CONF" ${confPath}
else
  ${sudo}rm -f "$TMP_CONF"
  echo "WG_UPDATE_PEER_ERROR: hasil konfigurasi tidak valid" >&2
  exit 1
fi
${runtimeUpdate}echo "WG_UPDATE_PEER_SUCCESS:NAME=${safeName}|IP=${allowedDisplay}"
`.trim();
}

/**
 * Rotate a peer's keypair (and optional PSK) in-place while keeping its name and AllowedIPs.
 */
export function buildRotatePeerKeyCommand(
  opts: {
    interfaceName?: string;
    publicKey: string;
    name?: string;
    allowedIps: string;
    usePresharedKey?: boolean;
    isDisabled?: boolean;
  },
  useSudo = false,
  sudoPass?: string
): string {
  const iface = assertValidInterface(opts.interfaceName);
  const confPath = `/etc/wireguard/${iface}.conf`;
  const oldKey = opts.publicKey.trim();
  if (!isValidWgPublicKey(oldKey)) {
    throw new Error('Invalid WireGuard public key format');
  }
  const safeName = (opts.name || 'user').replace(/[^a-zA-Z0-9_.\-]/g, '_') || 'user';
  const { display: allowedDisplay, wgSet: allowedWgSet } = normalizeAllowedIpsList(opts.allowedIps);
  const { auth, sudo } = buildSudoParts(useSudo, sudoPass);
  const authLine = auth ? `${auth}\n` : '';
  const usePsk = opts.usePresharedKey !== false;
  const qOldKey = shellQuote(oldKey);
  const pskGen = usePsk ? 'C_PSK=$(wg genpsk)\n' : 'C_PSK=""\n';
  const pskOutput = usePsk ? '|PSK=$C_PSK' : '';
  const runtimeSwap = opts.isDisabled
    ? ''
    : usePsk
      ? `PSK_TMP=$(mktemp)
trap 'rm -f "$PSK_TMP"' EXIT
umask 077
printf '%s\\n' "$C_PSK" > "$PSK_TMP"
${sudo}wg set ${iface} peer ${qOldKey} remove 2>/dev/null || true
${sudo}wg set ${iface} peer "$C_PUB" preshared-key "$PSK_TMP" allowed-ips ${shellQuote(allowedWgSet)} 2>/dev/null || true
rm -f "$PSK_TMP"\n`
      : `${sudo}wg set ${iface} peer ${qOldKey} remove 2>/dev/null || true
${sudo}wg set ${iface} peer "$C_PUB" allowed-ips ${shellQuote(allowedWgSet)} 2>/dev/null || true\n`;

  return `
set -e
${authLine}C_PRIV=$(wg genkey)
C_PUB=$(printf "%s" "$C_PRIV" | wg pubkey)
${pskGen}
TMP_CONF="${confPath}.rotate.tmp.$$"
${sudo}awk -v oldkey=${qOldKey} -v newpub="$C_PUB" -v newpsk="$C_PSK" -v usepsk="${usePsk ? '1' : '0'}" '
  function flush_block(is_dis,    n, i, line, trimmed, match_key, wrote_psk, pref) {
    n = split(block, arr, "\\n")
    match_key = 0
    for (i = 1; i <= n; i++) {
      if (i == n && arr[i] == "") continue
      line = arr[i]
      if (is_dis) sub(/^[ \\t]*#[ \\t]?/, "", line)
      trimmed = line; sub(/^[ \\t]+/, "", trimmed); sub(/[ \\t\\r]+$/, "", trimmed)
      if (trimmed ~ /^PublicKey[ \\t]*=/) {
        val = trimmed; sub(/^PublicKey[ \\t]*=[ \\t]*/, "", val); sub(/[ \\t]+$/, "", val)
        if (val == oldkey) match_key = 1
      }
    }
    if (match_key) {
      if (is_dis) print "# WG_DISABLED_BEGIN"
      pref = is_dis ? "# " : ""
      wrote_psk = 0
      for (i = 1; i <= n; i++) {
        if (i == n && arr[i] == "") continue
        line = arr[i]
        if (is_dis) sub(/^[ \\t]*#[ \\t]?/, "", line)
        trimmed = line; sub(/^[ \\t]+/, "", trimmed); sub(/[ \\t\\r]+$/, "", trimmed)
        if (trimmed ~ /^PublicKey[ \\t]*=/) {
          print pref "PublicKey = " newpub
        } else if (trimmed ~ /^PresharedKey[ \\t]*=/) {
          if (usepsk == "1") {
            print pref "PresharedKey = " newpsk
            wrote_psk = 1
          }
        } else {
          print pref line
        }
      }
      if (usepsk == "1" && !wrote_psk) {
        print pref "PresharedKey = " newpsk
      }
      if (is_dis) print "# WG_DISABLED_END"
    } else {
      if (is_dis) print "# WG_DISABLED_BEGIN"
      printf "%s", block
      if (is_dis) print "# WG_DISABLED_END"
    }
    block = ""
  }
  {
    trimmed = $0; sub(/^[ \\t]+/, "", trimmed); sub(/[ \\t\\r]+$/, "", trimmed)
    if (trimmed == "# WG_DISABLED_BEGIN") {
      if (in_peer) { flush_block(0); in_peer = 0 }
      in_disabled = 1
      block = ""
      next
    }
    if (trimmed == "# WG_DISABLED_END" && in_disabled) {
      flush_block(1)
      in_disabled = 0
      next
    }
    if (in_disabled) {
      block = block $0 "\\n"
      next
    }
    if (trimmed ~ /^\\[Peer\\]$/) {
      if (in_peer) flush_block(0)
      in_peer = 1
      block = $0 "\\n"
      next
    }
    if (trimmed ~ /^\\[Interface\\]$/) {
      if (in_peer) { flush_block(0); in_peer = 0 }
      print
      next
    }
    if (in_peer) {
      block = block $0 "\\n"
      next
    }
    print
  }
  END {
    if (in_disabled) flush_block(1)
    else if (in_peer) flush_block(0)
  }
' ${confPath} | ${sudo}sh -c 'umask 077; cat > "$1"' _ "$TMP_CONF"

if ${sudo}grep -q '^\\[Interface\\]' "$TMP_CONF"; then
  ${sudo}chmod 600 "$TMP_CONF"
  ${sudo}mv "$TMP_CONF" ${confPath}
else
  ${sudo}rm -f "$TMP_CONF"
  echo "WG_ROTATE_PEER_ERROR: hasil konfigurasi tidak valid" >&2
  exit 1
fi
${runtimeSwap}echo "WG_ROTATE_PEER_SUCCESS:NAME=${safeName}|OLD_PUB=${oldKey}|PRIV=$C_PRIV|PUB=$C_PUB${pskOutput}|IP=${allowedDisplay}"
`.trim();
}

export function parseRotatePeerOutput(output: string): {
  name: string;
  oldPublicKey: string;
  clientPrivateKey: string;
  clientPublicKey: string;
  presharedKey?: string;
  clientIp: string;
} | null {
  const line = output.split('\n').find(l => l.includes('WG_ROTATE_PEER_SUCCESS:'));
  if (!line) return null;
  const raw = line.replace('WG_ROTATE_PEER_SUCCESS:', '').trim();
  const result: Record<string, string> = {};
  for (const p of raw.split('|')) {
    const eqIdx = p.indexOf('=');
    if (eqIdx > 0) result[p.slice(0, eqIdx).trim()] = p.slice(eqIdx + 1).trim();
  }
  if (!result.PUB || !result.IP || !result.PRIV) return null;
  return {
    name: result.NAME || 'user',
    oldPublicKey: result.OLD_PUB || '',
    clientPrivateKey: result.PRIV,
    clientPublicKey: result.PUB,
    ...(result.PSK ? { presharedKey: result.PSK } : {}),
    clientIp: result.IP,
  };
}

function assertValidBackupFilename(filename: string): string {
  const clean = filename.trim();
  if (!isValidArchiveName(clean) || !clean.endsWith('.tar.gz')) {
    throw new Error(`Invalid backup filename: ${filename}`);
  }
  return clean;
}

/**
 * List WireGuard config backups stored in /etc/wireguard/backups/.
 */
export function buildListBackupsCommand(useSudo = false, sudoPass?: string): string {
  const { auth, sudo } = buildSudoParts(useSudo, sudoPass);
  const authPrefix = auth ? `${auth} ; ` : '';
  return `${authPrefix}echo "---WG_BACKUPS_START---" ; if ${sudo}test -d /etc/wireguard/backups; then ${sudo}find /etc/wireguard/backups -maxdepth 1 -type f -name '*.tar.gz' -exec stat -c '%n|%s|%Y' {} + 2>/dev/null || true ; fi ; echo "---WG_BACKUPS_END---"`;
}

export function parseBackupList(rawOutput: string): WireguardBackupItem[] {
  const start = rawOutput.indexOf('---WG_BACKUPS_START---');
  const end = rawOutput.indexOf('---WG_BACKUPS_END---');
  const slice = start !== -1
    ? rawOutput.slice(start + '---WG_BACKUPS_START---'.length, end !== -1 ? end : undefined)
    : rawOutput;

  const items: WireguardBackupItem[] = [];
  for (const line of slice.split('\n')) {
    const trimmed = line.trim();
    if (!trimmed) continue;
    const parts = trimmed.split('|');
    if (parts.length < 3) continue;
    const fullPath = parts[0] || '';
    const filename = fullPath.split('/').pop() || '';
    if (!filename.endsWith('.tar.gz')) continue;
    const sizeBytes = Number(parts[1]) || 0;
    const mtimeSec = Number(parts[2]) || 0;
    const modifiedAt = mtimeSec > 0
      ? new Date(mtimeSec * 1000).toISOString()
      : '';
    items.push({ filename, sizeBytes, modifiedAt });
  }
  return items.sort((a, b) => b.modifiedAt.localeCompare(a.modifiedAt) || b.filename.localeCompare(a.filename));
}

/**
 * Create a timestamped backup archive of /etc/wireguard (excluding /etc/wireguard/backups).
 */
export function buildCreateBackupCommand(useSudo = false, sudoPass?: string, label?: string): string {
  const { auth, sudo } = buildSudoParts(useSudo, sudoPass);
  const authLine = auth ? `${auth}\n` : '';
  const safeLabel = label ? label.replace(/[^a-zA-Z0-9_\-]/g, '').slice(0, 24) : '';
  const suffix = safeLabel ? `-${safeLabel}` : '';
  return `
set -e
umask 077
${authLine}${sudo}mkdir -p /etc/wireguard/backups
${sudo}chmod 700 /etc/wireguard/backups
B_NAME="wg-backup-$(date +'%Y%m%d-%H%M%S')${suffix}.tar.gz"
${sudo}tar -czf "/etc/wireguard/backups/$B_NAME" --exclude='wireguard/backups' -C /etc wireguard
${sudo}chmod 600 "/etc/wireguard/backups/$B_NAME"
echo "WG_BACKUP_CREATED:$B_NAME"
`.trim();
}

/**
 * Output a backup archive as base64 for direct local download.
 */
export function buildDownloadBackupCommand(filename: string, useSudo = false, sudoPass?: string): string {
  const safeName = assertValidBackupFilename(filename);
  const { auth, sudo } = buildSudoParts(useSudo, sudoPass);
  const authPrefix = auth ? `${auth} ; ` : '';
  const qPath = shellQuote(`/etc/wireguard/backups/${safeName}`);
  return `${authPrefix}echo "---WG_BACKUP_B64_START---" ; ${sudo}base64 ${qPath} | tr -d '\\r\\n' ; echo "" ; echo "---WG_BACKUP_B64_END---"`;
}

export function parseBackupBase64(rawOutput: string): string {
  const start = rawOutput.indexOf('---WG_BACKUP_B64_START---');
  const end = rawOutput.indexOf('---WG_BACKUP_B64_END---');
  if (start === -1 || end === -1 || end <= start) return '';
  return rawOutput
    .slice(start + '---WG_BACKUP_B64_START---'.length, end)
    .replace(/\s+/g, '');
}

/**
 * Delete a server-side WireGuard backup archive.
 */
export function buildDeleteBackupCommand(filename: string, useSudo = false, sudoPass?: string): string {
  const safeName = assertValidBackupFilename(filename);
  const { auth, sudo } = buildSudoParts(useSudo, sudoPass);
  const authPrefix = auth ? `${auth} ; ` : '';
  return `${authPrefix}${sudo}rm -f ${shellQuote(`/etc/wireguard/backups/${safeName}`)} && echo "WG_BACKUP_DELETED"`;
}

/**
 * Restore /etc/wireguard from a server-side backup archive (creates a safety pre-restore snapshot first).
 */
export function buildRestoreBackupCommand(
  filename: string,
  useSudo = false,
  sudoPass?: string,
  interfaceName?: string
): string {
  const safeName = assertValidBackupFilename(filename);
  const iface = interfaceName ? assertValidInterface(interfaceName) : '';
  const { auth, sudo } = buildSudoParts(useSudo, sudoPass);
  const authLine = auth ? `${auth}\n` : '';
  const qPath = shellQuote(`/etc/wireguard/backups/${safeName}`);
  const restartLine = iface
    ? `if ${sudo}test -f /etc/wireguard/${iface}.conf; then ${sudo}systemctl restart wg-quick@${iface} 2>/dev/null || (${sudo}wg-quick down ${iface} 2>/dev/null || true ; ${sudo}wg-quick up ${iface} 2>/dev/null) || true; fi`
    : '';

  return `
set -e
umask 077
${authLine}if ! ${sudo}test -f ${qPath}; then echo "WG_RESTORE_ERROR: file backup tidak ditemukan" >&2; exit 1; fi
${sudo}tar -tzf ${qPath} >/dev/null
if ${sudo}tar -tzf ${qPath} | grep -Eq '(^/|\\.\\./|\\.\\.$)'; then echo "WG_RESTORE_ERROR: arsip tidak aman" >&2; exit 1; fi
if ${sudo}tar -tzf ${qPath} | grep -qvE '^wireguard(/|$)'; then echo "WG_RESTORE_ERROR: arsip bukan backup /etc/wireguard" >&2; exit 1; fi
if ${sudo}tar -tvzf ${qPath} | grep -Eq '^[lhcbps]'; then echo "WG_RESTORE_ERROR: arsip mengandung link/device yang tidak diizinkan" >&2; exit 1; fi
${sudo}mkdir -p /etc/wireguard/backups
${sudo}tar -czf "/etc/wireguard/backups/wg-pre-restore-$(date +'%Y%m%d-%H%M%S').tar.gz" --exclude='wireguard/backups' -C /etc wireguard 2>/dev/null || true
${sudo}tar -xzf ${qPath} -C /etc
${sudo}chmod 700 /etc/wireguard
${sudo}chmod 600 /etc/wireguard/*.conf 2>/dev/null || true
${restartLine}
echo "WG_RESTORE_SUCCESS:${safeName}"
`.trim();
}

/**
 * Restore /etc/wireguard from a remote temporary .tar.gz file (e.g., uploaded via SFTP to avoid ARG_MAX limits).
 */
export function buildRestoreFromFileCommand(
  remoteTempPath: string,
  useSudo = false,
  sudoPass?: string,
  interfaceName?: string
): string {
  const cleanPath = remoteTempPath.trim();
  if (!/^\/tmp\/boba-wg-restore-[a-zA-Z0-9._-]+\.tar\.gz$/.test(cleanPath)) {
    throw new Error('Invalid temporary backup file path');
  }
  const iface = interfaceName ? assertValidInterface(interfaceName) : '';
  const { auth, sudo } = buildSudoParts(useSudo, sudoPass);
  const authLine = auth ? `${auth}\n` : '';
  const qPath = shellQuote(cleanPath);
  const restartLine = iface
    ? `if ${sudo}test -f /etc/wireguard/${iface}.conf; then ${sudo}systemctl restart wg-quick@${iface} 2>/dev/null || (${sudo}wg-quick down ${iface} 2>/dev/null || true ; ${sudo}wg-quick up ${iface} 2>/dev/null) || true; fi`
    : '';

  return `
set -e
umask 077
${authLine}trap 'rm -f ${qPath}' EXIT
if ! test -f ${qPath}; then echo "WG_RESTORE_ERROR: file upload tidak ditemukan" >&2; exit 1; fi
tar -tzf ${qPath} >/dev/null
if tar -tzf ${qPath} | grep -Eq '(^/|\\.\\./|\\.\\.$)'; then echo "WG_RESTORE_ERROR: arsip tidak aman" >&2; exit 1; fi
if tar -tzf ${qPath} | grep -qvE '^wireguard(/|$)'; then echo "WG_RESTORE_ERROR: arsip bukan backup /etc/wireguard" >&2; exit 1; fi
if tar -tvzf ${qPath} | grep -Eq '^[lhcbps]'; then echo "WG_RESTORE_ERROR: arsip mengandung link/device yang tidak diizinkan" >&2; exit 1; fi
${sudo}mkdir -p /etc/wireguard/backups
${sudo}tar -czf "/etc/wireguard/backups/wg-pre-restore-$(date +'%Y%m%d-%H%M%S').tar.gz" --exclude='wireguard/backups' -C /etc wireguard 2>/dev/null || true
${sudo}tar -xzf ${qPath} -C /etc
${sudo}chmod 700 /etc/wireguard
${sudo}chmod 600 /etc/wireguard/*.conf 2>/dev/null || true
${restartLine}
echo "WG_RESTORE_SUCCESS:upload"
`.trim();
}

/**
 * Restore /etc/wireguard from a local .tar.gz archive encoded in base64.
 */
export function buildRestoreFromBase64Command(
  base64Content: string,
  useSudo = false,
  sudoPass?: string,
  interfaceName?: string
): string {
  const cleanB64 = base64Content.replace(/\s+/g, '');
  if (!cleanB64 || !/^[A-Za-z0-9+/=]+$/.test(cleanB64)) {
    throw new Error('Invalid base64 backup archive');
  }
  const iface = interfaceName ? assertValidInterface(interfaceName) : '';
  const { auth, sudo } = buildSudoParts(useSudo, sudoPass);
  const authLine = auth ? `${auth}\n` : '';
  const restartLine = iface
    ? `if ${sudo}test -f /etc/wireguard/${iface}.conf; then ${sudo}systemctl restart wg-quick@${iface} 2>/dev/null || (${sudo}wg-quick down ${iface} 2>/dev/null || true ; ${sudo}wg-quick up ${iface} 2>/dev/null) || true; fi`
    : '';

  return `
set -e
umask 077
${authLine}TMP_ARC=$(mktemp)
trap 'rm -f "$TMP_ARC"' EXIT
base64 -d << 'B64_EOF' > "$TMP_ARC"
${cleanB64}
B64_EOF
tar -tzf "$TMP_ARC" >/dev/null
if tar -tzf "$TMP_ARC" | grep -Eq '(^/|\\.\\./|\\.\\.$)'; then echo "WG_RESTORE_ERROR: arsip tidak aman" >&2; exit 1; fi
if tar -tzf "$TMP_ARC" | grep -qvE '^wireguard(/|$)'; then echo "WG_RESTORE_ERROR: arsip bukan backup /etc/wireguard" >&2; exit 1; fi
if tar -tvzf "$TMP_ARC" | grep -Eq '^[lhcbps]'; then echo "WG_RESTORE_ERROR: arsip mengandung link/device yang tidak diizinkan" >&2; exit 1; fi
${sudo}mkdir -p /etc/wireguard/backups
${sudo}tar -czf "/etc/wireguard/backups/wg-pre-restore-$(date +'%Y%m%d-%H%M%S').tar.gz" --exclude='wireguard/backups' -C /etc wireguard 2>/dev/null || true
${sudo}tar -xzf "$TMP_ARC" -C /etc
${sudo}chmod 700 /etc/wireguard
${sudo}chmod 600 /etc/wireguard/*.conf 2>/dev/null || true
${restartLine}
echo "WG_RESTORE_SUCCESS:upload"
`.trim();
}

/**
 * Run quick diagnostic checks for WireGuard routing, firewall, NAT, MSS clamping, MTU, and kernel tuning.
 */
export function buildHealthCheckCommand(
  useSudo = false,
  sudoPass?: string,
  interfaceName = 'wg0',
  listenPort = 51820,
  hasIpv6 = false
): string {
  const iface = assertValidInterface(interfaceName);
  const safePort = isValidPortNumber(listenPort) ? Number(listenPort) : 51820;
  const { auth, sudo } = buildSudoParts(useSudo, sudoPass);
  const authPrefix = auth ? `${auth} ; ` : '';
  const sockCmd = `(command -v ss >/dev/null 2>&1 && ${sudo}ss -uln 2>/dev/null || ${sudo}netstat -uln 2>/dev/null) | grep -Eq ":${safePort}([^0-9]|$)"`;
  const v6Check = hasIpv6
    ? `; (${sudo}ip6tables -t mangle -S FORWARD 2>/dev/null | grep -Eq "(^|[[:space:]])-[io][[:space:]]+${iface}([[:space:]]|$).*TCPMSS") && echo "TCPMSS_RULE_V6=yes" || echo "TCPMSS_RULE_V6=no"`
    : '';

  return [
    authPrefix.replace(/ ; $/, ''),
    'echo "---WG_HEALTH_START---"',
    `echo "IP_FORWARD_V4=$(sysctl -n net.ipv4.ip_forward 2>/dev/null || echo unknown)"`,
    hasIpv6
      ? `echo "IP_FORWARD_V6=$(sysctl -n net.ipv6.conf.all.forwarding 2>/dev/null || echo unknown)"`
      : 'echo "IP_FORWARD_V6=na"',
    `echo "MTU_ACTIVE=$(cat /sys/class/net/${iface}/mtu 2>/dev/null || echo down)"`,
    `echo "TCP_CC=$(sysctl -n net.ipv4.tcp_congestion_control 2>/dev/null || echo unknown)"`,
    `echo "RMEM_MAX=$(sysctl -n net.core.rmem_max 2>/dev/null || echo 0)"`,
    `echo "MTU_PROBING=$(sysctl -n net.ipv4.tcp_mtu_probing 2>/dev/null || echo unknown)"`,
    `echo "RP_FILTER=$(sysctl -n net.ipv4.conf.all.rp_filter 2>/dev/null || echo unknown)"`,
    `(${sockCmd}) && echo "LISTEN_SOCKET=yes" || echo "LISTEN_SOCKET=no"`,
    `(${sudo}iptables -t nat -S POSTROUTING 2>/dev/null | grep -q 'MASQUERADE') && echo "NAT_MASQ=yes" || echo "NAT_MASQ=no"`,
    `(${sudo}iptables -S FORWARD 2>/dev/null | grep -Eq -- "-i ${iface}([[:space:]]|$).*-j ACCEPT") && echo "FWD_ACCEPT=yes" || echo "FWD_ACCEPT=no"`,
    `(${sudo}iptables -t mangle -S FORWARD 2>/dev/null | grep -Eq -- "(^|[[:space:]])-[io][[:space:]]+${iface}([[:space:]]|$).*TCPMSS") && echo "TCPMSS_RULE=yes" || echo "TCPMSS_RULE=no"${v6Check}`,
    `(${sudo}iptables -C FORWARD -i ${iface} -o ${iface} -j DROP 2>/dev/null) && echo "CLIENT_ISOLATION=yes" || echo "CLIENT_ISOLATION=no"`,
    `if command -v ufw >/dev/null 2>&1 && ${sudo}ufw status 2>/dev/null | grep -qi "Status: active"; then (${sudo}ufw status 2>/dev/null | grep -Eq "${safePort}/udp.*ALLOW") && echo "FIREWALL_PORT=ufw_open" || echo "FIREWALL_PORT=ufw_closed"; elif command -v firewall-cmd >/dev/null 2>&1 && ${sudo}firewall-cmd --state >/dev/null 2>&1; then ((${sudo}firewall-cmd --list-ports 2>/dev/null | grep -Eq "(^|[[:space:]])${safePort}/udp([[:space:]]|$)") || (${sudo}firewall-cmd --list-services 2>/dev/null | grep -Eq "(^|[[:space:]])wireguard([[:space:]]|$)")) && echo "FIREWALL_PORT=firewalld_open" || echo "FIREWALL_PORT=firewalld_closed"; else echo "FIREWALL_PORT=inactive"; fi`,
    'echo "---WG_HEALTH_END---"',
  ].filter(Boolean).join(' ; ');
}

export function parseHealthCheckOutput(rawOutput: string): WireguardHealthCheckResult {
  const map: Record<string, string> = {};
  for (const line of rawOutput.split('\n')) {
    const trimmed = line.trim();
    const eq = trimmed.indexOf('=');
    if (eq > 0 && /^[A-Z0-9_]+$/.test(trimmed.slice(0, eq))) {
      map[trimmed.slice(0, eq)] = trimmed.slice(eq + 1).trim();
    }
  }

  const items: WireguardHealthCheckItem[] = [];

  const fwdV4 = map.IP_FORWARD_V4 || 'unknown';
  items.push({
    id: 'ip_forward_v4',
    label: 'IPv4 Forwarding',
    value: fwdV4 === '1' ? 'Aktif (1)' : fwdV4,
    status: fwdV4 === '1' ? 'ok' : (fwdV4 === '0' ? 'fail' : 'warn'),
    hint: fwdV4 === '1' ? undefined : 'Aktifkan lewat tombol Optimasi agar client bisa routing trafik.',
  });

  if (map.IP_FORWARD_V6 && map.IP_FORWARD_V6 !== 'na') {
    const fwdV6 = map.IP_FORWARD_V6;
    items.push({
      id: 'ip_forward_v6',
      label: 'IPv6 Forwarding',
      value: fwdV6 === '1' ? 'Aktif (1)' : fwdV6,
      status: fwdV6 === '1' ? 'ok' : 'warn',
      hint: fwdV6 === '1' ? undefined : 'Diperlukan untuk routing dual-stack IPv6.',
    });
  }

  const sock = map.LISTEN_SOCKET || 'no';
  items.push({
    id: 'listen_socket',
    label: 'Socket UDP Listen',
    value: sock === 'yes' ? 'Mendengarkan' : 'Tidak terdeteksi',
    status: sock === 'yes' ? 'ok' : 'fail',
    hint: sock === 'yes' ? undefined : 'Pastikan service WireGuard aktif dan ListenPort benar.',
  });

  const fw = map.FIREWALL_PORT || 'inactive';
  items.push({
    id: 'firewall_port',
    label: 'Firewall Port UDP',
    value: fw === 'ufw_open'
      ? 'UFW: Dibuka'
      : fw === 'firewalld_open'
        ? 'firewalld: Dibuka'
        : fw === 'ufw_closed'
          ? 'UFW: Belum dibuka'
          : fw === 'firewalld_closed'
            ? 'firewalld: Belum dibuka'
            : 'UFW/firewalld tidak aktif',
    status: fw === 'ufw_open' || fw === 'firewalld_open'
      ? 'ok'
      : fw === 'ufw_closed' || fw === 'firewalld_closed'
        ? 'fail'
        : 'info',
    hint: fw === 'ufw_closed' || fw === 'firewalld_closed'
      ? 'Buka port UDP di menu Firewall agar client bisa handshake.'
      : undefined,
  });

  const nat = map.NAT_MASQ || 'no';
  items.push({
    id: 'nat_masq',
    label: 'NAT MASQUERADE',
    value: nat === 'yes' ? 'Aktif' : 'Tidak ditemukan',
    status: nat === 'yes' ? 'ok' : 'warn',
    hint: nat === 'yes' ? undefined : 'Dibutuhkan agar client Full Tunnel dapat mengakses internet.',
  });

  const fwdAccept = map.FWD_ACCEPT || 'no';
  items.push({
    id: 'fwd_accept',
    label: 'Rule FORWARD Interface',
    value: fwdAccept === 'yes' ? 'Aktif' : 'Tidak ditemukan',
    status: fwdAccept === 'yes' ? 'ok' : 'warn',
    hint: fwdAccept === 'yes' ? undefined : 'Periksa aturan iptables FORWARD PostUp interface.',
  });

  const tcpmss = map.TCPMSS_RULE || 'no';
  items.push({
    id: 'tcpmss',
    label: 'TCP MSS Clamping',
    value: tcpmss === 'yes' ? 'Aktif' : 'Belum aktif',
    status: tcpmss === 'yes' ? 'ok' : 'warn',
    hint: tcpmss === 'yes' ? undefined : 'Aktifkan lewat tombol Optimasi untuk cegah HTTPS/SSH macet.',
  });

  const mtuVal = map.MTU_ACTIVE || 'down';
  const mtuNum = Number(mtuVal);
  items.push({
    id: 'mtu',
    label: 'MTU Interface Aktif',
    value: mtuVal === 'down' ? 'Interface tidak aktif' : mtuVal,
    status: mtuVal === 'down'
      ? 'warn'
      : mtuNum <= 1420 && mtuNum >= 1280
        ? 'ok'
        : 'warn',
    hint: mtuNum > 1420 ? 'Disarankan 1380–1420 agar tidak terfragmentasi di PPPoE/4G.' : undefined,
  });

  const cc = map.TCP_CC || 'unknown';
  items.push({
    id: 'tcp_cc',
    label: 'TCP Congestion Control',
    value: cc,
    status: cc === 'bbr' ? 'ok' : 'info',
    hint: cc === 'bbr' ? undefined : 'BBR dapat diaktifkan via tombol Optimasi jika kernel mendukung.',
  });

  const rmem = Number(map.RMEM_MAX || '0');
  items.push({
    id: 'rmem_max',
    label: 'UDP Buffer (rmem_max)',
    value: rmem > 0 ? formatBytes(rmem) : 'Tidak terbaca',
    status: rmem >= 4 * 1024 * 1024 ? 'ok' : 'warn',
    hint: rmem >= 4 * 1024 * 1024 ? undefined : 'Buffer default kecil; tombol Optimasi menaikkannya ke 25 MB.',
  });

  const probing = map.MTU_PROBING || 'unknown';
  items.push({
    id: 'mtu_probing',
    label: 'TCP MTU Probing',
    value: probing === '1' || probing === '2' ? `Aktif (${probing})` : probing,
    status: probing === '1' || probing === '2' ? 'ok' : 'warn',
    hint: probing === '1' || probing === '2' ? undefined : 'Aktifkan lewat tombol Optimasi untuk pemulihan PMTU.',
  });

  const iso = map.CLIENT_ISOLATION === 'yes';
  items.push({
    id: 'client_isolation',
    label: 'Isolasi Antar Client',
    value: iso ? 'Aktif (DROP)' : 'Nonaktif (peer bisa saling akses)',
    status: 'info',
  });

  const summary = {
    ok: items.filter(i => i.status === 'ok').length,
    warn: items.filter(i => i.status === 'warn').length,
    fail: items.filter(i => i.status === 'fail').length,
  };

  return { items, summary, clientIsolationActive: iso };
}

/**
 * Parse WireGuard transfer strings like "2.14 MiB received" or "100 B sent" into bytes.
 */
export function parseTransferBytes(value?: string): number {
  if (!value) return 0;
  const match = value.trim().match(/^([\d.]+)\s*(B|KiB|MiB|GiB|TiB|KB|MB|GB|TB)/i);
  if (!match?.[1] || !match?.[2]) return 0;
  const num = Number(match[1]);
  if (!Number.isFinite(num) || num < 0) return 0;
  const unit = match[2].toLowerCase();
  const mult: Record<string, number> = {
    b: 1,
    kb: 1000,
    mb: 1000 ** 2,
    gb: 1000 ** 3,
    tb: 1000 ** 4,
    kib: 1024,
    mib: 1024 ** 2,
    gib: 1024 ** 3,
    tib: 1024 ** 4,
  };
  return Math.round(num * (mult[unit] || 1));
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return '0 B';
  const units = ['B', 'KiB', 'MiB', 'GiB', 'TiB'];
  let idx = 0;
  let val = bytes;
  while (val >= 1024 && idx < units.length - 1) {
    val /= 1024;
    idx++;
  }
  return `${val >= 100 || idx === 0 ? val.toFixed(0) : val.toFixed(2)} ${units[idx]}`;
}
