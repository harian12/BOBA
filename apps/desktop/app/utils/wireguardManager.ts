import {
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
  clientPrivateKey?: string;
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
}

export interface WireguardAddPeerOptions {
  interfaceName?: string;
  name: string;
  clientIp: string;
  dns?: string;
  allowedIpsRouting?: 'split' | 'full';
  usePresharedKey?: boolean;
  presharedKey?: string;
  clientPrivateKey?: string;
  clientPublicKey?: string;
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
  persistentKeepalive?: number;
  rawConfig: string;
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
  const auth = sudoPass && sudoPass.trim()
    ? `echo ${shellQuote(sudoPass)} | sudo -S -v 2>/dev/null || true`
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
export function extractClientCommentName(line: string): string | null {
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
  const listInterfaces = `((${sudo}wg show interfaces 2>/dev/null || true ; ${sudo}find /etc/wireguard -maxdepth 1 -type f -name '*.conf' 2>/dev/null | sed 's|.*/||; s|\\.conf$||' || true) | tr ' ' '\\n' | grep -E '^[a-zA-Z0-9][a-zA-Z0-9_-]{0,14}$' | sort -u | tr '\\n' ' ')`;

  return [
    sudoAuth,
    'echo "---WG_CHECK_START---"',
    `echo "TARGET_IFACE=${iface}"`,
    'command -v wg >/dev/null 2>&1 && echo "INSTALLED=true" || echo "INSTALLED=false"',
    'command -v wg-quick >/dev/null 2>&1 && echo "WG_QUICK=true" || echo "WG_QUICK=false"',
    `echo "INTERFACES=$(${listInterfaces})"`,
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
  const availableInterfaces = interfacesMatch?.[1]
    ? Array.from(new Set(
        interfacesMatch[1]
          .trim()
          .split(/\s+/)
          .filter(name => isValidWgInterfaceName(name))
      )).sort((a, b) => {
        if (a === 'wg0') return -1;
        if (b === 'wg0') return 1;
        const aWg = /^wg(\d+)$/.exec(a);
        const bWg = /^wg(\d+)$/.exec(b);
        if (aWg && bWg) return Number(aWg[1]) - Number(bWg[1]);
        if (aWg) return -1;
        if (bWg) return 1;
        return a.localeCompare(b, undefined, { numeric: true });
      })
    : undefined;

  let isActive = false;
  let sawInterfaceSection = false;
  let hasConfListenPort = false;
  let hasConfPeerEndpoint = false;
  let interfaceName = targetIfaceMatch?.[1] || 'wg0';
  let serverPublicKey: string | undefined;
  let serverPrivateKey: string | undefined;
  let serverAddress = '10.99.0.1/24';
  let listenPort = 51820;

  // Map to hold peers from config and runtime
  const peerMap = new Map<string, WireguardPeer>();

  const lines = rawOutput.split('\n');
  let inConfSection = false;
  let inInterface = false;
  let currentRuntimePeer: WireguardPeer | null = null;
  let pendingClientName = '';
  let currentConfPeer: { name?: string; publicKey?: string; presharedKey?: string; allowedIps?: string } | null = null;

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
    } else {
      peerMap.set(currentConfPeer.publicKey, {
        name: currentConfPeer.name || `User-${peerMap.size + 1}`,
        publicKey: currentConfPeer.publicKey,
        presharedKey: currentConfPeer.presharedKey,
        allowedIps: currentConfPeer.allowedIps || '',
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
        if (!isNaN(p)) listenPort = p;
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
      // Parsing /etc/wireguard/wg0.conf
      const clientName = extractClientCommentName(line);
      if (clientName) {
        pendingClientName = clientName;
        if (currentConfPeer && !currentConfPeer.name) {
          currentConfPeer.name = clientName;
        }
        continue;
      }

      if (line === '[Peer]') {
        flushConfPeer();
        inInterface = false;
        currentConfPeer = {
          name: pendingClientName,
          publicKey: '',
          presharedKey: undefined,
          allowedIps: '',
        };
        pendingClientName = '';
        continue;
      }

      if (line === '[Interface]') {
        flushConfPeer();
        inInterface = true;
        sawInterfaceSection = true;
        continue;
      }

      const addressMatch = inInterface ? line.match(/^Address\s*=\s*(.+)$/i) : null;
      const listenPortMatch = inInterface ? line.match(/^ListenPort\s*=\s*(\d+)$/i) : null;
      const privateKeyMatch = inInterface ? line.match(/^PrivateKey\s*=\s*(.+)$/i) : null;
      const publicKeyMatch = line.match(/^PublicKey\s*=\s*(.+)$/i);
      const presharedKeyMatch = line.match(/^PresharedKey\s*=\s*(.+)$/i);
      const allowedIpsMatch = line.match(/^AllowedIPs\s*=\s*(.+)$/i);
      const peerEndpointMatch = !inInterface ? line.match(/^Endpoint\s*=\s*(.+)$/i) : null;

      if (addressMatch?.[1]) {
        serverAddress = addressMatch[1].trim() || serverAddress;
      } else if (listenPortMatch?.[1]) {
        hasConfListenPort = true;
        const p = parseInt(listenPortMatch[1].trim(), 10);
        if (!isNaN(p)) listenPort = p;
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
  const keepalive = opts.persistentKeepalive ?? 25;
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
    `PersistentKeepalive = ${keepalive}`,
  );

  return lines.join('\n') + '\n';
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
  const sysctlLines = hasIpv6
    ? 'printf "net.ipv4.ip_forward=1\\nnet.ipv6.conf.all.forwarding=1\\n"'
    : 'echo "net.ipv4.ip_forward=1"';
  const sysctlFallback = hasIpv6
    ? `${sudo}sysctl -w net.ipv4.ip_forward=1 2>/dev/null || true ; ${sudo}sysctl -w net.ipv6.conf.all.forwarding=1 2>/dev/null || true`
    : `${sudo}sysctl -w net.ipv4.ip_forward=1 2>/dev/null || true`;
  const postUpLine = hasIpv6
    ? `PostUp = iptables -A FORWARD -i ${iface} -j ACCEPT; iptables -A FORWARD -o ${iface} -j ACCEPT; iptables -t nat -A POSTROUTING -o DEF_IFACE_PLACEHOLDER -j MASQUERADE; ip6tables -A FORWARD -i ${iface} -j ACCEPT 2>/dev/null || true; ip6tables -A FORWARD -o ${iface} -j ACCEPT 2>/dev/null || true; ip6tables -t nat -A POSTROUTING -o DEF_IFACE_PLACEHOLDER -j MASQUERADE 2>/dev/null || true`
    : `PostUp = iptables -A FORWARD -i ${iface} -j ACCEPT; iptables -A FORWARD -o ${iface} -j ACCEPT; iptables -t nat -A POSTROUTING -o DEF_IFACE_PLACEHOLDER -j MASQUERADE`;
  const postDownLine = hasIpv6
    ? `PostDown = iptables -D FORWARD -i ${iface} -j ACCEPT; iptables -D FORWARD -o ${iface} -j ACCEPT; iptables -t nat -D POSTROUTING -o DEF_IFACE_PLACEHOLDER -j MASQUERADE; ip6tables -D FORWARD -i ${iface} -j ACCEPT 2>/dev/null || true; ip6tables -D FORWARD -o ${iface} -j ACCEPT 2>/dev/null || true; ip6tables -t nat -D POSTROUTING -o DEF_IFACE_PLACEHOLDER -j MASQUERADE 2>/dev/null || true`
    : `PostDown = iptables -D FORWARD -i ${iface} -j ACCEPT; iptables -D FORWARD -o ${iface} -j ACCEPT; iptables -t nat -D POSTROUTING -o DEF_IFACE_PLACEHOLDER -j MASQUERADE`;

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

echo "=== 2. Mengaktifkan IP Forwarding Kernel ==="
${sudo}mkdir -p /etc/sysctl.d
${sysctlLines} | ${sudo}tee /etc/sysctl.d/99-wireguard.conf >/dev/null
${sudo}sysctl -p /etc/sysctl.d/99-wireguard.conf 2>/dev/null || { ${sysctlFallback}; }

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
DEF_IFACE=$(ip route show default 2>/dev/null | awk '{print $5}' | head -n1)
[ -z "$DEF_IFACE" ] && DEF_IFACE=$(ip -6 route show default 2>/dev/null | awk '{print $5}' | head -n1)
[ -z "$DEF_IFACE" ] && DEF_IFACE="eth0"
echo "Interface default: $DEF_IFACE"

echo "=== 5. Membuat Konfigurasi ${confPath} ==="
${sudo}sh -c 'umask 077; cat > "${confPath}"' << 'EOF'
[Interface]
Address = ${serverAddress}
ListenPort = ${listenPort}
PrivateKey = SERVER_PRIV_PLACEHOLDER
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
    ? `PSK_TMP=$(mktemp)
trap 'rm -f "$PSK_TMP"' EXIT
umask 077
printf '%s\\n' "$C_PSK" > "$PSK_TMP"
${sudo}wg set ${iface} peer "$C_PUB" preshared-key "$PSK_TMP" allowed-ips ${shellQuote(clientIpForWgSet)} 2>/dev/null || true
rm -f "$PSK_TMP"`
    : `${sudo}wg set ${iface} peer "$C_PUB" allowed-ips ${shellQuote(clientIpForWgSet)} 2>/dev/null || true`;
  const pskOutputPart = usePsk ? '|PSK=$C_PSK' : '';

  return `
set -e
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
  {
    trimmed = $0
    sub(/^[ \t]+/, "", trimmed)
    sub(/[ \t\r]+$/, "", trimmed)
    if (trimmed ~ /^\[Peer\]$/) {
      flush_block()
      in_peer = 1
      block = $0 "\\n"
      next
    }
    if (trimmed ~ /^\[Interface\]$/) {
      flush_block()
      in_peer = 0
      block = $0 "\\n"
      next
    }
    if (in_peer) {
      block = block $0 "\\n"
      if (trimmed ~ /^PublicKey[ \t]*=/) {
        val = trimmed
        sub(/^PublicKey[ \t]*=[ \t]*/, "", val)
        sub(/[ \t]+$/, "", val)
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
  END { flush_block() }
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

# Jika ada file .conf di /root atau /home atau /etc/wireguard, bersihkan juga
if [ -n ${shellQuote(cleanName)} ]; then
  ${sudo}rm -f "/root/${cleanName}.conf" "/etc/wireguard/clients/${cleanName}.conf" "/etc/wireguard/${cleanName}.conf" 2>/dev/null || true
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
    return `${authPrefix}${sudo}systemctl stop wg-quick@${iface} 2>/dev/null || ${sudo}wg-quick down ${iface} 2>/dev/null || true ; echo "WG_STOPPED"`;
  }
  if (action === 'start') {
    return `${authPrefix}${sudo}systemctl start wg-quick@${iface} 2>/dev/null || ${sudo}wg-quick up ${iface} 2>/dev/null || true ; echo "WG_STARTED"`;
  }
  return `${authPrefix}${sudo}systemctl restart wg-quick@${iface} 2>/dev/null || (${sudo}wg-quick down ${iface} 2>/dev/null ; ${sudo}wg-quick up ${iface} 2>/dev/null) || true ; echo "WG_RESTARTED"`;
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
  const cleanupSysctl = `if [ -z "$(${sudo}find /etc/wireguard -maxdepth 1 -type f -name '*.conf' 2>/dev/null)" ]; then ${sudo}rm -f /etc/sysctl.d/99-wireguard.conf; fi`;
  return `${authPrefix}${sudo}systemctl stop wg-quick@${iface} 2>/dev/null || ${sudo}wg-quick down ${iface} 2>/dev/null || true ; ${sudo}systemctl disable wg-quick@${iface} 2>/dev/null || true ; ${sudo}rm -f ${confPath} ; ${cleanupSysctl} ; echo "WG_UNINSTALLED_OK"`;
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
    `${sudo}wg show ${iface} 2>/dev/null | grep -A 5 -F -- ${quotedKey} || echo "(Peer belum pernah mengirim handshake/traffic)"`,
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
