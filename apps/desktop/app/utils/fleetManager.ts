import { assessThresholds, worstLevel, type ThresholdLevel } from './monitoringThresholds.ts';

export const MAX_JUMP_HOPS = 3;

export interface MinimalSessionRef {
  id: string;
  folder_id: string | null;
  name: string;
  host: string;
  port: number;
  username: string;
  auth_type: 'password' | 'key';
  password?: string;
  key_id?: string;
  jump_host_id?: string;
}

export interface MinimalKeyRef {
  id: string;
  name: string;
  private_key: string;
  passphrase?: string;
}

export interface ResolvedJumpHop {
  host: string;
  port: number;
  username: string;
  password: string | null;
  private_key: string | null;
  passphrase: string | null;
}

export interface JumpChainResolution {
  hops: ResolvedJumpHop[];
  chainSessions: MinimalSessionRef[];
  error?: string;
  missingJumpHostId?: string;
}

export type FleetHostStatus = 'online' | 'offline' | 'auth_error' | 'checking' | 'idle';

export interface FleetHostSnapshot {
  sessionId: string;
  name: string;
  host: string;
  port: number;
  folderId: string | null;
  viaJump: boolean;
  jumpHostId?: string;
  status: FleetHostStatus;
  latencyMs?: number;
  uptime?: string;
  cpuPercent?: number;
  ramPercent?: number;
  swapPercent?: number;
  diskPercent?: number;
  loadRatio?: number;
  loadText?: string;
  cpuCores?: number;
  worstLevel?: ThresholdLevel;
  nearestSslDays?: number | null;
  reusedActive?: boolean;
  lastCheckedAt?: number;
  error?: string;
}

export type BroadcastRiskLevel = 'safe' | 'caution' | 'danger';

export interface BroadcastRiskAssessment {
  level: BroadcastRiskLevel;
  reasons: string[];
  requiresConfirmPhrase: boolean;
}

export type BroadcastTargetStatus =
  | 'queued'
  | 'running'
  | 'success'
  | 'error'
  | 'timeout'
  | 'cancelled';

export interface BroadcastTargetResult {
  sessionId: string;
  name: string;
  host: string;
  status: BroadcastTargetStatus;
  exitCode?: number;
  stdout: string;
  stderr?: string;
  durationMs?: number;
  error?: string;
}

/**
 * Resolves the ProxyJump chain from outermost bastion (index 0) to innermost hop.
 * Rejects self-references, cycles, missing jump hosts/keys, and chains > MAX_JUMP_HOPS.
 */
export function resolveJumpChain(
  session: MinimalSessionRef,
  allSessions: MinimalSessionRef[],
  allKeys: MinimalKeyRef[] = [],
): JumpChainResolution {
  const byId = new Map<string, MinimalSessionRef>();
  for (const s of allSessions) {
    byId.set(s.id, s);
  }
  const keyById = new Map<string, MinimalKeyRef>();
  for (const k of allKeys) {
    keyById.set(k.id, k);
  }

  const visited = new Set<string>([session.id]);
  const reversedSessions: MinimalSessionRef[] = [];
  const reversedHops: ResolvedJumpHop[] = [];
  let cursor = session.jump_host_id?.trim() || '';

  while (cursor) {
    if (visited.has(cursor)) {
      return {
        hops: [],
        chainSessions: [],
        error: `Terdeteksi loop ProxyJump pada sesi "${cursor}".`,
      };
    }
    if (reversedHops.length >= MAX_JUMP_HOPS) {
      return {
        hops: [],
        chainSessions: [],
        error: `Rantai ProxyJump melebihi batas maksimal ${MAX_JUMP_HOPS} hop.`,
      };
    }
    const hopSession = byId.get(cursor);
    if (!hopSession) {
      return {
        hops: [],
        chainSessions: [],
        missingJumpHostId: cursor,
        error: `Jump host (ID: ${cursor}) tidak ditemukan di Vault.`,
      };
    }
    visited.add(cursor);

    let privateKey: string | null = null;
    let passphrase: string | null = null;
    if (hopSession.auth_type === 'key') {
      if (!hopSession.key_id) {
        return {
          hops: [],
          chainSessions: [],
          error: `Jump host "${hopSession.name || hopSession.host}" memakai auth key tetapi belum memiliki SSH Key.`,
        };
      }
      const keyItem = keyById.get(hopSession.key_id);
      if (!keyItem) {
        return {
          hops: [],
          chainSessions: [],
          error: `SSH Key untuk jump host "${hopSession.name || hopSession.host}" tidak ditemukan di Vault.`,
        };
      }
      privateKey = keyItem.private_key;
      passphrase = keyItem.passphrase || null;
    }

    reversedSessions.push(hopSession);
    reversedHops.push({
      host: hopSession.host,
      port: hopSession.port,
      username: hopSession.username,
      password: hopSession.auth_type === 'password' ? hopSession.password || null : null,
      private_key: privateKey,
      passphrase,
    });

    cursor = hopSession.jump_host_id?.trim() || '';
  }

  reversedSessions.reverse();
  reversedHops.reverse();

  return {
    hops: reversedHops,
    chainSessions: reversedSessions,
  };
}

/**
 * Checks whether setting `targetId.jump_host_id = candidateJumpId` would introduce
 * a cycle or exceed MAX_JUMP_HOPS.
 */
export function wouldCreateJumpCycle(
  targetId: string,
  candidateJumpId: string,
  allSessions: MinimalSessionRef[],
): boolean {
  if (!candidateJumpId) return false;
  if (candidateJumpId === targetId) return true;

  const byId = new Map<string, MinimalSessionRef>();
  for (const s of allSessions) byId.set(s.id, s);

  const visited = new Set<string>([targetId]);
  let cursor: string | undefined = candidateJumpId;
  let hops = 0;

  while (cursor) {
    if (visited.has(cursor)) return true;
    hops += 1;
    if (hops > MAX_JUMP_HOPS) return true;
    visited.add(cursor);
    const next = byId.get(cursor);
    if (!next) return false;
    cursor = next.jump_host_id?.trim() || undefined;
  }
  return false;
}

export function formatJumpChainPreview(
  target: Pick<MinimalSessionRef, 'name' | 'host' | 'port'>,
  chainSessions: Array<Pick<MinimalSessionRef, 'name' | 'host' | 'port'>>,
): string {
  const parts = ['PC Anda'];
  for (const s of chainSessions) {
    const label = s.name ? `${s.name} (${s.host}:${s.port})` : `${s.host}:${s.port}`;
    parts.push(label);
  }
  const targetLabel = target.name
    ? `${target.name} (${target.host || '?'}:${target.port || 22})`
    : `${target.host || '?'}:${target.port || 22}`;
  parts.push(targetLabel);
  return parts.join(' -> ');
}

export function isAuthErrorMessage(err: unknown): boolean {
  const s = String(err ?? '').toLowerCase();
  return (
    s.includes('auth') ||
    s.includes('password') ||
    s.includes('passphrase') ||
    s.includes('credential') ||
    s.includes('permission denied') ||
    s.includes('key not accepted') ||
    s.includes('tidak ditemukan di vault')
  );
}

/**
 * Applies Fleet probe metrics to a snapshot using `monitoringThresholds.ts`.
 */
export function buildFleetSnapshotFromProbe(
  base: FleetHostSnapshot,
  metrics: {
    cpu_usage?: number;
    cpu_cores?: number;
    ram_percent?: number;
    swap_percent?: number;
    disk_percent?: number;
    uptime?: string;
    load_avg?: string;
  },
  latencyMs: number,
  reusedActive: boolean,
  now = Date.now(),
): FleetHostSnapshot {
  const readings = assessThresholds(metrics);
  const loadReading = readings.find((r) => r.key === 'load');
  const cores = Math.max(1, Number(metrics.cpu_cores) || 1);
  const firstLoad = String(metrics.load_avg ?? '')
    .split(',')[0]
    ?.trim();
  const load1 = firstLoad ? Number.parseFloat(firstLoad) : Number.NaN;
  const loadRatio = Number.isFinite(load1) ? Math.round((load1 / cores) * 100) / 100 : (loadReading ? loadReading.percent / 100 : 0);

  return {
    ...base,
    status: 'online',
    latencyMs,
    uptime: metrics.uptime || '',
    cpuPercent: typeof metrics.cpu_usage === 'number' ? metrics.cpu_usage : 0,
    ramPercent: typeof metrics.ram_percent === 'number' ? metrics.ram_percent : 0,
    swapPercent: typeof metrics.swap_percent === 'number' ? metrics.swap_percent : 0,
    diskPercent: typeof metrics.disk_percent === 'number' ? metrics.disk_percent : 0,
    cpuCores: cores,
    loadRatio,
    loadText: metrics.load_avg || '',
    worstLevel: worstLevel(readings),
    reusedActive,
    lastCheckedAt: now,
    error: undefined,
  };
}

/**
 * Runs async tasks with a global concurrency limit and an optional per-bucket cap
 * (e.g., max 2 concurrent probes through the same ProxyJump bastion to respect MaxSessions).
 */
export async function runWithConcurrency<T, R>(
  items: T[],
  options: {
    concurrency: number;
    perBucketMax?: number;
    getBucketKey?: (item: T) => string | null | undefined;
    isCancelled?: () => boolean;
    stopOnError?: boolean;
    onErrorItem?: (result: R) => boolean;
  },
  worker: (item: T, index: number) => Promise<R>,
): Promise<R[]> {
  const limit = Math.max(1, Math.min(20, Math.floor(options.concurrency) || 1));
  const bucketLimit = options.perBucketMax ? Math.max(1, Math.floor(options.perBucketMax)) : limit;
  const pending: Array<{ item: T; index: number }> = items.map((item, index) => ({ item, index }));
  const results = new Array<R>(items.length);
  const bucketActive = new Map<string, number>();
  let globalActive = 0;
  let stopped = false;

  return await new Promise<R[]>((resolve) => {
    const drain = () => {
      if (pending.length === 0 && globalActive === 0) {
        resolve(results);
        return;
      }

      if (stopped || options.isCancelled?.()) {
        if (globalActive === 0) {
          resolve(results);
        }
        return;
      }

      let launched = false;
      while (globalActive < limit && pending.length > 0 && !stopped && !options.isCancelled?.()) {
        let pickIdx = -1;
        for (let i = 0; i < pending.length; i++) {
          const entry = pending[i]!;
          const key = options.getBucketKey?.(entry.item);
          if (!key) {
            pickIdx = i;
            break;
          }
          const activeInBucket = bucketActive.get(key) || 0;
          if (activeInBucket < bucketLimit) {
            pickIdx = i;
            break;
          }
        }
        if (pickIdx === -1) break;

        const [entry] = pending.splice(pickIdx, 1);
        if (!entry) break;
        const bucketKey = options.getBucketKey?.(entry.item) || null;
        globalActive += 1;
        if (bucketKey) {
          bucketActive.set(bucketKey, (bucketActive.get(bucketKey) || 0) + 1);
        }
        launched = true;

        Promise.resolve()
          .then(() => worker(entry.item, entry.index))
          .then((res) => {
            results[entry.index] = res;
            if (options.stopOnError && options.onErrorItem?.(res)) {
              stopped = true;
            }
          })
          .finally(() => {
            globalActive -= 1;
            if (bucketKey) {
              const nextVal = (bucketActive.get(bucketKey) || 1) - 1;
              if (nextVal <= 0) bucketActive.delete(bucketKey);
              else bucketActive.set(bucketKey, nextVal);
            }
            drain();
          });
      }

      if (!launched && globalActive === 0 && pending.length > 0) {
        resolve(results);
      }
    };

    drain();
  });
}

const DANGER_PATTERNS: Array<{ re: RegExp; reason: string }> = [
  { re: /(?:^|[;&|]\s*|\bsudo\s+)rm\s+-[a-zA-Z]*r[a-zA-Z]*f[a-zA-Z]*\b|(?:^|[;&|]\s*|\bsudo\s+)rm\s+-[a-zA-Z]*f[a-zA-Z]*r[a-zA-Z]*\b/i, reason: 'Menghapus file/folder secara paksa (rm -rf).' },
  { re: /\bmkfs(\.[a-z0-9]+)?\b/i, reason: 'Memformat filesystem/partisi (mkfs).' },
  { re: /\bdd\s+if=/i, reason: 'Menulis raw block device (dd if=).' },
  { re: /\b(shutdown|reboot|poweroff|halt|init\s+0|init\s+6)\b/i, reason: 'Mematikan atau me-reboot server.' },
  { re: /\b(iptables\s+-F|nft\s+flush\s+ruleset|ufw\s+disable)\b/i, reason: 'Menonaktifkan atau menghapus aturan firewall.' },
  { re: /\bsystemctl\s+(stop|disable|mask)\s+ssh(d)?(\.service)?\b/i, reason: 'Menghentikan layanan SSH (risiko terkunci).' },
  { re: /\bpasswd\b|\bchpasswd\b/i, reason: 'Mengubah kata sandi akun Linux.' },
  { re: /\bDROP\s+(DATABASE|TABLE|SCHEMA)\b/i, reason: 'Menghapus database/tabel.' },
  { re: /\bchmod\s+(-R\s+)?777\b/i, reason: 'Membuka permission penuh 777.' },
  { re: /\bcurl\b[^|\n]*\|\s*(sh|bash)\b|\bwget\b[^|\n]*\|\s*(sh|bash)\b/i, reason: 'Menjalankan script langsung dari internet (curl/wget | sh).' },
];

const CAUTION_PATTERNS: Array<{ re: RegExp; reason: string }> = [
  { re: /\bsystemctl\s+(restart|reload|stop)\b/i, reason: 'Me-restart atau menghentikan layanan.' },
  { re: /\b(apt|apt-get|dnf|yum|apk|pacman)\s+(upgrade|dist-upgrade|remove|purge|del)\b/i, reason: 'Mengubah atau menghapus paket sistem.' },
  { re: /\bdocker\s+(rm|rmi|system\s+prune|compose\s+down)\b/i, reason: 'Menghapus container/image atau menghentikan stack.' },
  { re: /\bsudo\b/i, reason: 'Menjalankan perintah dengan hak akses root/sudo.' },
  { re: /\bcrontab\s+-r\b/i, reason: 'Menghapus seluruh jadwal cron.' },
];

export function classifyBroadcastRisk(command: string): BroadcastRiskAssessment {
  const cmd = String(command ?? '').trim();
  if (!cmd) {
    return { level: 'safe', reasons: [], requiresConfirmPhrase: false };
  }

  const dangerReasons = DANGER_PATTERNS.filter((p) => p.re.test(cmd)).map((p) => p.reason);
  if (dangerReasons.length > 0) {
    return {
      level: 'danger',
      reasons: dangerReasons,
      requiresConfirmPhrase: true,
    };
  }

  const cautionReasons = CAUTION_PATTERNS.filter((p) => p.re.test(cmd)).map((p) => p.reason);
  if (cautionReasons.length > 0) {
    return {
      level: 'caution',
      reasons: cautionReasons,
      requiresConfirmPhrase: false,
    };
  }

  return { level: 'safe', reasons: [], requiresConfirmPhrase: false };
}

export function formatBroadcastMarkdownReport(
  command: string,
  results: BroadcastTargetResult[],
  generatedAt = new Date().toISOString(),
): string {
  const okCount = results.filter((r) => r.status === 'success').length;
  const failCount = results.filter((r) => r.status === 'error' || r.status === 'timeout').length;
  const cancelCount = results.filter((r) => r.status === 'cancelled').length;

  const lines: string[] = [
    '# Laporan Broadcast Command BOBA',
    '',
    `- **Waktu:** ${generatedAt}`,
    `- **Total Target:** ${results.length}`,
    `- **Sukses:** ${okCount} | **Gagal/Timeout:** ${failCount} | **Dibatalkan:** ${cancelCount}`,
    '',
    '## Perintah',
    '```sh',
    command.trim(),
    '```',
    '',
    '## Ringkasan per Server',
    '| Server | Host | Status | Exit | Durasi |',
    '| --- | --- | --- | --- | --- |',
  ];

  for (const r of results) {
    const safeName = r.name.split('|').join('\\|');
    const dur = r.durationMs !== undefined ? `${r.durationMs} ms` : '-';
    const code = r.exitCode !== undefined ? String(r.exitCode) : '-';
    lines.push(`| ${safeName} | ${r.host} | ${r.status} | ${code} | ${dur} |`);
  }

  lines.push('', '## Detail Output');
  for (const r of results) {
    lines.push('', `### ${r.name} (${r.host}) - ${r.status}`);
    if (r.error) {
      lines.push(`**Error:** ${r.error}`);
    }
    const stdout = r.stdout.trim();
    if (stdout) {
      lines.push('```text', stdout, '```');
    }
    const stderr = (r.stderr || '').trim();
    if (stderr) {
      lines.push('**Stderr:**', '```text', stderr, '```');
    }
    if (!stdout && !stderr && !r.error) {
      lines.push('_(tidak ada output)_');
    }
  }

  return lines.join('\n');
}

/**
 * Reads cached SSL domain expiry info stored by NetworkSslModal (`boba_ssl_domains_*`).
 * Safe in non-browser environments (returns null).
 */
export function getCachedNearestSslDays(sessionId: string): number | null {
  if (typeof localStorage === 'undefined') return null;
  try {
    const exactKeys = new Set([
      `boba_ssl_domains_${sessionId}`,
      `boba_ssl_${sessionId}`,
    ]);
    let minDays: number | null = null;
    for (let i = 0; i < localStorage.length; i++) {
      const k = localStorage.key(i);
      if (!k) continue;
      if (
        exactKeys.has(k) ||
        k.startsWith(`boba_ssl_domains_${sessionId}_`) ||
        k.startsWith(`boba_ssl_${sessionId}_`)
      ) {
        const raw = localStorage.getItem(k);
        if (!raw) continue;
        const parsed = JSON.parse(raw);
        const list = Array.isArray(parsed) ? parsed : [];
        for (const item of list) {
          const days = typeof item === 'object' && item !== null ? Number(item.daysRemaining ?? item.days_remaining) : Number.NaN;
          if (Number.isFinite(days) && (minDays === null || days < minDays)) {
            minDays = Math.floor(days);
          }
        }
      }
    }
    return minDays;
  } catch {
    return null;
  }
}

export function formatFleetCsvExport(snapshots: FleetHostSnapshot[]): string {
  const esc = (val: unknown): string => {
    let s = String(val ?? '');
    if (/^[=+\-@\t\r]/.test(s)) s = `'${s}`;
    return `"${s.split('"').join('""')}"`;
  };
  const header = ['Nama', 'Host', 'Port', 'Via Jump', 'Status', 'Latensi (ms)', 'CPU %', 'RAM %', 'Swap %', 'Disk %', 'Load Ratio', 'SSL Hari', 'Uptime', 'Error'];
  const rows = snapshots.map((s) => [
    s.name,
    s.host,
    s.port,
    s.viaJump ? 'Ya' : 'Tidak',
    s.status,
    s.latencyMs ?? '',
    s.cpuPercent ?? '',
    s.ramPercent ?? '',
    s.swapPercent ?? '',
    s.diskPercent ?? '',
    s.loadRatio ?? '',
    s.nearestSslDays ?? '',
    s.uptime ?? '',
    s.error ?? '',
  ].map(esc).join(','));
  return [header.map(esc).join(','), ...rows].join('\n');
}
