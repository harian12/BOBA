/**
 * Host-scoped AI Copilot Memory & Step Playbook Cache.
 *
 * Stored locally under `<appDataDir>/ai/copilot-memory.json` (outside the
 * encrypted vault and never uploaded to cloud sync).
 *
 * Three memory layers per host:
 * 1. Semantic Memory  (`facts`)     : OS, paths, services, operational habits.
 * 2. Procedural Memory (`playbooks`): Successful command/tool sequences.
 * 3. Episodic Memory  (`incidents`) : Past security breaches / hacks & IOCs
 *    so future security checks automatically re-verify prior attack vectors.
 *
 * Retrieval is 100% local (zero LLM tokens) and injected into the system prompt
 * as a bounded Smart Prompt block.
 */

import type {
  AiToolCall,
  CachedStepItem,
  CachedStepPlaybook,
  HostCopilotMemory,
  SecurityIncidentRecord,
  ServerMemoryFactCategory,
} from '../types/index.ts';
import type { LocalStateBridge } from './chatArchive.ts';

const MEMORY_CACHE_FILE = 'ai/copilot-memory.json';
const SAVE_DEBOUNCE_MS = 1000;
const MAX_PLAYBOOKS_PER_HOST = 40;
const MAX_FACTS_PER_HOST = 30;
const MAX_INCIDENTS_PER_HOST = 25;
const MAX_STEPS_PER_PLAYBOOK = 10;

export interface CopilotMemoryStoreData {
  version: 1;
  hosts: Record<string, HostCopilotMemory>;
}

export interface MemoryPromptResult {
  text: string;
  matchedPlaybooks: number;
  matchedIncidents: number;
  factCount: number;
}

let saveTimer: ReturnType<typeof setTimeout> | null = null;
let pendingStore: { data: CopilotMemoryStoreData; bridge?: LocalStateBridge } | null = null;

async function resolveBridge(bridge?: LocalStateBridge): Promise<LocalStateBridge> {
  if (bridge) return bridge;
  const mod = await import('../services/tauriBridge');
  return mod.tauriBridge;
}

export function createEmptyMemoryStore(): CopilotMemoryStoreData {
  return { version: 1, hosts: {} };
}

export function createEmptyHostMemory(hostKey: string): HostCopilotMemory {
  return {
    hostKey,
    facts: [],
    playbooks: [],
    incidents: [],
    updatedAt: Date.now(),
  };
}

/**
 * Normalize a server host into a consistent lookup key across sessions/tabs.
 */
export function normalizeHostKey(host?: string | null): string | null {
  if (!host || typeof host !== 'string') return null;
  const cleaned = host.trim().toLowerCase();
  if (!cleaned) return null;
  return cleaned;
}

/**
 * Strip potential secrets/tokens before persisting commands or notes to disk.
 */
export function sanitizeMemoryText(text: string): string {
  if (!text) return '';
  return text
    .replace(/-----BEGIN [A-Z0-9 ]+ PRIVATE KEY-----[\s\S]*?-----END [A-Z0-9 ]+ PRIVATE KEY-----/g, '[REDACTED_PRIVATE_KEY]')
    .replace(/\b(Bearer|Basic)\s+[A-Za-z0-9\-._~+/]+=*/gi, '$1 [REDACTED]')
    .replace(/\b(sk-[A-Za-z0-9]{16,}|ghp_[A-Za-z0-9]{20,}|gho_[A-Za-z0-9]{20,}|AIza[0-9A-Za-z\-_]{20,})\b/g, '[REDACTED_TOKEN]')
    .replace(/((?:password|passwd|pwd|secret|token|api[_-]?key|auth[_-]?key)\s*[:=]\s*)(['"]?)[^\s'"]+\2/gi, '$1$2[REDACTED]$2');
}

const STOPWORDS = new Set([
  // Indonesian
  'yang', 'dan', 'atau', 'di', 'ke', 'dari', 'ini', 'itu', 'untuk', 'pada',
  'dengan', 'apa', 'apakah', 'bagaimana', 'kenapa', 'mengapa', 'tolong', 'coba',
  'cek', 'check', 'lihat', 'periksa', 'tampilkan', 'buat', 'server', 'nya',
  'dong', 'nih', 'ya', 'aja', 'saja', 'lagi', 'masih', 'bisa', 'ada', 'gak',
  'tidak', 'sudah', 'belum', 'kalau', 'jika', 'saat', 'hari', 'sekarang',
  // English
  'the', 'and', 'or', 'in', 'on', 'at', 'to', 'from', 'this', 'that', 'for',
  'with', 'what', 'how', 'why', 'please', 'can', 'you', 'show', 'check', 'get',
  'is', 'are', 'was', 'were', 'be', 'do', 'does', 'did', 'have', 'has', 'had',
  'my', 'our', 'your', 'now', 'still', 'also', 'about',
]);

/**
 * Lightweight Indonesian <-> English DevOps synonym canonicalization (0 LLM tokens).
 * Maps common bilingual terms to a shared canonical token so cross-language queries match.
 */
const DEVOPS_SYNONYMS: Record<string, string> = {
  keamanan: 'security',
  aman: 'security',
  dibobol: 'breach',
  bobol: 'breach',
  disusupi: 'breach',
  susup: 'breach',
  hacked: 'breach',
  hack: 'breach',
  layanan: 'service',
  servis: 'service',
  penyimpanan: 'disk',
  harddisk: 'disk',
  storage: 'disk',
  ruang: 'disk',
  memori: 'memory',
  ram: 'memory',
  basisdata: 'database',
  db: 'database',
  konfigurasi: 'config',
  pengaturan: 'config',
  jaringan: 'network',
  koneksi: 'network',
  proses: 'process',
  jalur: 'path',
  folder: 'path',
  direktori: 'path',
  sertifikat: 'ssl',
  https: 'ssl',
  tls: 'ssl',
  cadangan: 'backup',
  berhenti: 'down',
  mati: 'down',
  lambat: 'slow',
  lemot: 'slow',
  penuh: 'full',
};

export function tokenizeQuery(text: string): string[] {
  const cleaned = text
    .toLowerCase()
    .replace(/[^a-z0-9_./:-]+/g, ' ')
    .trim();
  if (!cleaned) return [];
  const seen = new Set<string>();
  const tokens: string[] = [];
  for (const raw of cleaned.split(/\s+/)) {
    const tok = raw.replace(/^[./:-]+|[./:-]+$/g, '');
    if (tok.length < 2 || STOPWORDS.has(tok)) continue;
    const canonical = DEVOPS_SYNONYMS[tok] || tok;
    if (!seen.has(canonical)) {
      seen.add(canonical);
      tokens.push(canonical);
    }
    if (canonical !== tok && !seen.has(tok)) {
      seen.add(tok);
      tokens.push(tok);
    }
  }
  return tokens;
}

function isUsableHostMemory(value: unknown): value is HostCopilotMemory {
  if (!value || typeof value !== 'object') return false;
  const v = value as Partial<HostCopilotMemory>;
  return (
    typeof v.hostKey === 'string' &&
    Array.isArray(v.facts) &&
    Array.isArray(v.playbooks) &&
    Array.isArray(v.incidents)
  );
}

export async function loadCopilotMemory(bridge?: LocalStateBridge): Promise<CopilotMemoryStoreData> {
  try {
    const b = await resolveBridge(bridge);
    const raw = await b.localStateLoad(MEMORY_CACHE_FILE);
    if (!raw || !raw.trim()) return createEmptyMemoryStore();
    const parsed = JSON.parse(raw) as Partial<CopilotMemoryStoreData>;
    if (!parsed || typeof parsed !== 'object' || !parsed.hosts || typeof parsed.hosts !== 'object') {
      return createEmptyMemoryStore();
    }
    const hosts: Record<string, HostCopilotMemory> = {};
    for (const [k, v] of Object.entries(parsed.hosts)) {
      const normalized = normalizeHostKey(k);
      if (normalized && isUsableHostMemory(v)) {
        hosts[normalized] = {
          hostKey: normalized,
          facts: v.facts.slice(0, MAX_FACTS_PER_HOST),
          playbooks: v.playbooks.slice(0, MAX_PLAYBOOKS_PER_HOST),
          incidents: v.incidents.slice(0, MAX_INCIDENTS_PER_HOST),
          updatedAt: typeof v.updatedAt === 'number' ? v.updatedAt : Date.now(),
        };
      }
    }
    return { version: 1, hosts };
  } catch {
    return createEmptyMemoryStore();
  }
}

async function writeMemoryStoreNow(data: CopilotMemoryStoreData, bridge?: LocalStateBridge): Promise<void> {
  try {
    const b = await resolveBridge(bridge);
    await b.localStateSave(MEMORY_CACHE_FILE, JSON.stringify(data));
  } catch (err) {
    console.warn('[aiMemoryCache] Failed to save host memory:', err);
  }
}

export function scheduleCopilotMemorySave(data: CopilotMemoryStoreData, bridge?: LocalStateBridge): void {
  pendingStore = { data, bridge };
  if (saveTimer) clearTimeout(saveTimer);
  saveTimer = setTimeout(() => {
    saveTimer = null;
    const payload = pendingStore;
    pendingStore = null;
    if (payload) {
      void writeMemoryStoreNow(payload.data, payload.bridge);
    }
  }, SAVE_DEBOUNCE_MS);
}

export async function flushCopilotMemory(bridge?: LocalStateBridge): Promise<void> {
  if (saveTimer) {
    clearTimeout(saveTimer);
    saveTimer = null;
  }
  const payload = pendingStore;
  pendingStore = null;
  if (payload) {
    await writeMemoryStoreNow(payload.data, bridge || payload.bridge);
  }
}

export function upsertServerFact(
  hostMem: HostCopilotMemory,
  input: { category: ServerMemoryFactCategory; key: string; value: string },
  now = Date.now(),
): void {
  const key = sanitizeMemoryText(input.key).trim().slice(0, 80);
  const value = sanitizeMemoryText(input.value).trim().slice(0, 240);
  if (!key || !value) return;

  const existing = hostMem.facts.find(
    (f) => f.category === input.category && f.key.toLowerCase() === key.toLowerCase(),
  );
  if (existing) {
    existing.value = value;
    existing.updatedAt = now;
  } else {
    hostMem.facts.unshift({
      id: `fact_${now}_${Math.random().toString(36).slice(2, 7)}`,
      category: input.category,
      key,
      value,
      updatedAt: now,
    });
    if (hostMem.facts.length > MAX_FACTS_PER_HOST) {
      hostMem.facts.sort((a, b) => b.updatedAt - a.updatedAt);
      hostMem.facts.length = MAX_FACTS_PER_HOST;
    }
  }
  hostMem.updatedAt = now;
}

function extractCommandOrQuery(tc: AiToolCall): string {
  if (tc.name === 'exec_command') {
    const cmd = tc.args?.command || tc.args?.cmd || tc.args?.bash || '';
    return sanitizeMemoryText(String(cmd)).trim().slice(0, 220);
  }
  if (tc.name === 'write_file') {
    return `write_file ${sanitizeMemoryText(String(tc.args?.path || '')).trim().slice(0, 180)}`;
  }
  if (tc.name === 'db_execute_query') {
    return sanitizeMemoryText(String(tc.args?.query || '')).trim().slice(0, 220);
  }
  if (tc.name === 'db_get_schema') {
    return `db_get_schema (${String(tc.args?.selectedDb || 'default')})`;
  }
  return tc.name;
}

const SOFT_COMMAND_ERROR_RE = /\b(command not found|not recognized as an internal|permission denied|no such file or directory|cannot access|invalid option|syntax error near unexpected token|failed to connect to bus)\b/i;

/**
 * Filter out shell commands that completed technically but failed to execute cleanly
 * (e.g., typo, missing binary, wrong path) so the cache only stores clean steps.
 */
function isCleanStepResult(tc: AiToolCall): boolean {
  if (tc.status !== 'completed') return false;
  if (tc.name !== 'exec_command') return true;
  const out = typeof tc.result === 'string' ? tc.result : JSON.stringify(tc.result || '');
  const trimmed = out.trim();
  if (!trimmed) return true;
  // Only reject short pure-error outputs so long log files containing the word "permission denied" aren't dropped
  if (trimmed.length < 260 && SOFT_COMMAND_ERROR_RE.test(trimmed)) {
    return false;
  }
  return true;
}

/**
 * Record a successful sequence of tool calls as a reusable procedural playbook.
 * Pass `sourceMessageId` to update the same turn's playbook in place instead of
 * accumulating partial-prefix duplicates across multi-step runs.
 */
export function recordSuccessfulPlaybook(
  hostMem: HostCopilotMemory,
  userQuery: string,
  toolCalls: AiToolCall[],
  now = Date.now(),
  sourceMessageId?: string,
): CachedStepPlaybook | null {
  const intent = sanitizeMemoryText(userQuery).trim().replace(/\s+/g, ' ').slice(0, 160);
  if (!intent || intent.startsWith('/')) return null;

  const cleanCalls = toolCalls.filter(isCleanStepResult);
  if (cleanCalls.length === 0) return null;

  const steps: CachedStepItem[] = [];
  const seenCmds = new Set<string>();
  for (const tc of cleanCalls) {
    const cmd = extractCommandOrQuery(tc);
    if (!cmd || seenCmds.has(`${tc.name}:${cmd}`)) continue;
    seenCmds.add(`${tc.name}:${cmd}`);
    steps.push({ toolName: tc.name, commandOrQuery: cmd });
    if (steps.length >= MAX_STEPS_PER_PLAYBOOK) break;
  }
  if (steps.length === 0) return null;

  const keywords = tokenizeQuery(`${intent} ${steps.map((s) => s.commandOrQuery).join(' ')}`).slice(0, 24);
  if (keywords.length === 0) return null;

  // If this exact user turn already saved a playbook (e.g. paused then resumed), update in place
  if (sourceMessageId) {
    const sameTurn = hostMem.playbooks.find((p) => p.sourceMessageId === sourceMessageId);
    if (sameTurn) {
      sameTurn.steps = steps;
      sameTurn.keywords = Array.from(new Set([...sameTurn.keywords, ...keywords])).slice(0, 24);
      sameTurn.lastUsedAt = now;
      hostMem.updatedAt = now;
      return sameTurn;
    }
  }

  // Deduplicate if an existing playbook has identical command signature
  const signature = steps.map((s) => `${s.toolName}:${s.commandOrQuery}`).join('|');
  const existing = hostMem.playbooks.find(
    (p) => p.steps.map((s) => `${s.toolName}:${s.commandOrQuery}`).join('|') === signature,
  );
  if (existing) {
    existing.successCount += 1;
    existing.lastUsedAt = now;
    existing.keywords = Array.from(new Set([...existing.keywords, ...keywords])).slice(0, 24);
    if (sourceMessageId) existing.sourceMessageId = sourceMessageId;
    hostMem.updatedAt = now;
    return existing;
  }

  const playbook: CachedStepPlaybook = {
    id: `pb_${now}_${Math.random().toString(36).slice(2, 7)}`,
    intent,
    keywords,
    steps,
    successCount: 1,
    lastUsedAt: now,
    ...(sourceMessageId ? { sourceMessageId } : {}),
  };
  hostMem.playbooks.unshift(playbook);

  if (hostMem.playbooks.length > MAX_PLAYBOOKS_PER_HOST) {
    hostMem.playbooks.sort((a, b) => (b.successCount * 100000 + b.lastUsedAt) - (a.successCount * 100000 + a.lastUsedAt));
    hostMem.playbooks.length = MAX_PLAYBOOKS_PER_HOST;
  }
  hostMem.updatedAt = now;
  return playbook;
}

/**
 * Lightweight deterministic extraction of server facts from completed tool outputs.
 */
export function extractFactsFromToolOutputs(
  hostMem: HostCopilotMemory,
  toolCalls: AiToolCall[],
  now = Date.now(),
): void {
  for (const tc of toolCalls) {
    if (tc.status !== 'completed') continue;
    const cmd = String(tc.args?.command || tc.args?.cmd || '').toLowerCase();
    const out = typeof tc.result === 'string' ? tc.result : JSON.stringify(tc.result || '');
    if (!out) continue;

    // OS detection from /etc/os-release or hostnamectl
    const osMatch = out.match(/PRETTY_NAME="([^"]{2,60})"/i) || out.match(/Operating System:\s*([^\r\n]{2,60})/i);
    if (osMatch?.[1]) {
      upsertServerFact(hostMem, { category: 'os', key: 'OS', value: osMatch[1].trim() }, now);
    }

    // Web servers & proxies
    if ((cmd.includes('nginx') || out.includes('nginx.service')) && /active \(running\)|nginx\.service/i.test(out)) {
      upsertServerFact(hostMem, { category: 'service', key: 'nginx', value: 'Aktif (systemd nginx.service)' }, now);
    }
    if ((cmd.includes('apache') || cmd.includes('httpd')) && /active \(running\)|apache2\.service|httpd\.service/i.test(out)) {
      upsertServerFact(hostMem, { category: 'service', key: 'apache', value: 'Aktif (Apache/httpd)' }, now);
    }
    if (cmd.includes('caddy') && /active \(running\)|caddy\.service/i.test(out)) {
      upsertServerFact(hostMem, { category: 'service', key: 'caddy', value: 'Aktif (Caddy)' }, now);
    }

    // Containers & process managers
    if ((cmd.includes('docker') || out.includes('CONTAINER ID')) && /CONTAINER ID|docker\.service/i.test(out)) {
      upsertServerFact(hostMem, { category: 'service', key: 'docker', value: 'Docker aktif di host ini' }, now);
    }
    if (cmd.includes('pm2') && /online|errored|PM2/i.test(out)) {
      upsertServerFact(hostMem, { category: 'service', key: 'pm2', value: 'Menggunakan PM2 process manager' }, now);
    }

    // Databases & caches
    if ((cmd.includes('postgres') || out.includes('postgresql.service')) && /active \(running\)|postgresql/i.test(out)) {
      upsertServerFact(hostMem, { category: 'database', key: 'postgresql', value: 'PostgreSQL aktif' }, now);
    }
    if ((cmd.includes('mysql') || cmd.includes('mariadb')) && /active \(running\)|mysql\.service|mariadb\.service/i.test(out)) {
      upsertServerFact(hostMem, { category: 'database', key: 'mysql', value: 'MySQL/MariaDB aktif' }, now);
    }
    if ((cmd.includes('redis') || out.includes('redis-server')) && /active \(running\)|PONG|redis\.service/i.test(out)) {
      upsertServerFact(hostMem, { category: 'database', key: 'redis', value: 'Redis aktif' }, now);
    }

    // Security / Firewall tools
    if (cmd.includes('ufw') && /Status:\s*active/i.test(out)) {
      upsertServerFact(hostMem, { category: 'network', key: 'ufw', value: 'Firewall UFW aktif' }, now);
    }
    if (cmd.includes('fail2ban') && /Number of jail|active \(running\)/i.test(out)) {
      upsertServerFact(hostMem, { category: 'network', key: 'fail2ban', value: 'Fail2ban aktif' }, now);
    }

    // Common app/config paths referenced successfully
    const appPathMatch = out.match(/(\/(?:var\/www|srv|opt|etc\/nginx\/sites-enabled)\/[A-Za-z0-9._-]+)/);
    if (appPathMatch?.[1] && !SOFT_COMMAND_ERROR_RE.test(out)) {
      const foundPath = appPathMatch[1].replace(/[.,;:!?]+$/, '');
      if (foundPath.length > 6) {
        const keyName = foundPath.startsWith('/etc/nginx') ? 'nginx-sites' : 'app-path';
        upsertServerFact(hostMem, { category: 'path', key: keyName, value: foundPath }, now);
      }
    }
  }
}

export function recordSecurityIncident(
  hostMem: HostCopilotMemory,
  input: {
    title: string;
    vector: string;
    indicators?: string[];
    checkCommands?: string[];
    status?: 'resolved' | 'monitoring';
  },
  now = Date.now(),
): SecurityIncidentRecord | null {
  const title = sanitizeMemoryText(input.title).trim().slice(0, 140);
  const vector = sanitizeMemoryText(input.vector).trim().slice(0, 160);
  if (!title || !vector) return null;

  const indicators = Array.from(
    new Set((input.indicators || []).map((i) => sanitizeMemoryText(i).trim().slice(0, 140)).filter(Boolean)),
  ).slice(0, 10);

  const checkCommands = Array.from(
    new Set((input.checkCommands || []).map((c) => sanitizeMemoryText(c).trim().slice(0, 180)).filter(Boolean)),
  ).slice(0, 6);

  const existing = hostMem.incidents.find(
    (inc) => inc.title.toLowerCase() === title.toLowerCase() || inc.vector.toLowerCase() === vector.toLowerCase(),
  );
  if (existing) {
    existing.indicators = Array.from(new Set([...existing.indicators, ...indicators])).slice(0, 10);
    existing.checkCommands = Array.from(new Set([...existing.checkCommands, ...checkCommands])).slice(0, 6);
    existing.status = input.status || existing.status;
    existing.lastCheckedAt = now;
    hostMem.updatedAt = now;
    return existing;
  }

  const record: SecurityIncidentRecord = {
    id: `inc_${now}_${Math.random().toString(36).slice(2, 7)}`,
    title,
    vector,
    indicators,
    checkCommands,
    status: input.status || 'monitoring',
    recordedAt: now,
  };
  hostMem.incidents.unshift(record);
  if (hostMem.incidents.length > MAX_INCIDENTS_PER_HOST) {
    hostMem.incidents.sort((a, b) => b.recordedAt - a.recordedAt);
    hostMem.incidents.length = MAX_INCIDENTS_PER_HOST;
  }
  hostMem.updatedAt = now;
  return record;
}

/**
 * Mark existing security incidents as freshly checked when a security audit turn completes.
 */
export function markIncidentsChecked(hostMem: HostCopilotMemory, now = Date.now()): void {
  if (!hostMem.incidents.length) return;
  for (const inc of hostMem.incidents) {
    inc.lastCheckedAt = now;
  }
  hostMem.updatedAt = now;
}

export function deleteHostMemoryItem(
  hostMem: HostCopilotMemory,
  kind: 'fact' | 'playbook' | 'incident',
  itemId: string,
  now = Date.now(),
): boolean {
  let before = 0;
  if (kind === 'fact') {
    before = hostMem.facts.length;
    hostMem.facts = hostMem.facts.filter((f) => f.id !== itemId);
    if (hostMem.facts.length !== before) {
      hostMem.updatedAt = now;
      return true;
    }
  } else if (kind === 'playbook') {
    before = hostMem.playbooks.length;
    hostMem.playbooks = hostMem.playbooks.filter((p) => p.id !== itemId);
    if (hostMem.playbooks.length !== before) {
      hostMem.updatedAt = now;
      return true;
    }
  } else if (kind === 'incident') {
    before = hostMem.incidents.length;
    hostMem.incidents = hostMem.incidents.filter((i) => i.id !== itemId);
    if (hostMem.incidents.length !== before) {
      hostMem.updatedAt = now;
      return true;
    }
  }
  return false;
}

const SECURITY_QUERY_RE = /\b(security|keamanan|aman|hack|hacked|dibobol|bobol|breach|compromised|malware|virus|backdoor|webshell|trojan|cryptominer|miner|xmrig|kinsing|intrusion|susup|disusupi|audit|rentan|vulnerability|bruteforce|brute\s*force|unauthorized|mencurigakan|suspicious|rootkit|firewall|ufw|iptables|fail2ban|authorized_keys|cron\s*job|crontab)\b/i;

export function isSecurityQuery(query: string): boolean {
  return SECURITY_QUERY_RE.test(query || '');
}

const BREACH_VECTOR_RE = /\b(xmrig|kinsing|cryptominer|webshell|backdoor|rootkit|reverse\s*shell|unauthorized\s*(?:ssh|user|key)|dibobol|kena\s*hack|pernah\s*di\s*hack|was\s*hacked|got\s*hacked|breach|compromised|malware|suspicious\s*(?:cron|process|binary|script))\b/i;

const USER_DECLARATIVE_BREACH_RE = /\b(pernah\s*(?:di\s*hack|dibobol|kena\s*hack|kemasukan|disusupi)|kemarin\s*(?:dibobol|kena\s*hack)|server\s*(?:ini\s*)?(?:dibobol|kena\s*hack|compromised|was\s*hacked|got\s*hacked))\b/i;

const QUESTION_QUERY_RE = /\b(apakah|apa\s+ada|cek\s+apakah|is\s+there|are\s+there|check\s+if|check\s+for)\b|\?/i;

const NEGATED_FINDING_RE = /\b(tidak\s+(?:ditemukan|ada|terdeteksi|terlihat)|nihil|bersih|server\s+aman|aman\s+dari|no\s+(?:malware|backdoor|webshell|rootkit|cryptominer|suspicious|unauthorized|signs?\s+of|evidence\s+of|compromise)|none\s+(?:found|detected)|0\s+(?:found|detected|ditemukan)|clean\s+of)\b/i;

const POSITIVE_FINDING_RE = /\b(ditemukan|terdeteksi|teridentifikasi|terindikasi|ada\s+(?:indikasi|binary|proses|file|cron|webshell|backdoor)|found\s+(?:suspicious|malicious|unauthorized|xmrig|kinsing|backdoor|webshell)|detected\s+(?:malware|backdoor|cryptominer|xmrig|kinsing|intrusion|compromise))\b/i;

const HARD_MALWARE_OUTPUT_RE = /\b(xmrig|kinsing|kdevtmpfsi|minerd|cpuminer|c3pool|moneroocean)\b/i;

function hasConfirmedBreachInAssistantOrTools(assistantText: string, toolCalls: AiToolCall[]): boolean {
  // 1. Hard malware signature found directly inside actual tool output
  for (const tc of toolCalls) {
    if (tc.status !== 'completed') continue;
    const out = typeof tc.result === 'string' ? tc.result : JSON.stringify(tc.result || '');
    if (HARD_MALWARE_OUTPUT_RE.test(out)) return true;
  }

  // 2. Sentence-level check on assistant response (ignore negated sentences like "Tidak ditemukan backdoor")
  const sentences = assistantText.split(/(?<=[.!\n])\s+/);
  for (const sentence of sentences) {
    if (!BREACH_VECTOR_RE.test(sentence)) continue;
    if (NEGATED_FINDING_RE.test(sentence)) continue;
    if (POSITIVE_FINDING_RE.test(sentence) || HARD_MALWARE_OUTPUT_RE.test(sentence)) {
      return true;
    }
  }
  return false;
}

/**
 * Automatically extract a SecurityIncidentRecord ONLY when:
 * - User declaratively reports past compromise/hack (not merely asking "is there a backdoor?"), OR
 * - Assistant / tool output confirms a non-negated security finding.
 */
export function extractSecurityIncidentFromTurn(
  hostMem: HostCopilotMemory,
  userQuery: string,
  assistantText: string,
  toolCalls: AiToolCall[],
  now = Date.now(),
): SecurityIncidentRecord | null {
  const userDeclaredBreach = USER_DECLARATIVE_BREACH_RE.test(userQuery) && !QUESTION_QUERY_RE.test(userQuery);
  const confirmedFinding = hasConfirmedBreachInAssistantOrTools(assistantText, toolCalls);

  if (!userDeclaredBreach && !confirmedFinding) return null;

  const toolOutputs = toolCalls
    .filter((tc) => tc.status === 'completed')
    .map((tc) => (typeof tc.result === 'string' ? tc.result : JSON.stringify(tc.result || '')))
    .join('\n');
  const combined = `${userQuery}\n${assistantText}\n${toolOutputs}`;

  // Extract suspicious paths/IOCs mentioned (e.g. /tmp/..., /dev/shm/..., /var/tmp/...)
  const pathMatches = (combined.match(/(?:\/tmp\/|\/dev\/shm\/|\/var\/tmp\/|\/etc\/cron\.[a-z]+\/)[A-Za-z0-9._-]+/g) || [])
    .map((p) => p.replace(/[.,;:!?]+$/, ''));
  const indicators = Array.from(new Set(pathMatches.filter(Boolean))).slice(0, 8);

  const checkCommands = toolCalls
    .filter((tc) => tc.status === 'completed' && tc.name === 'exec_command')
    .map((tc) => extractCommandOrQuery(tc))
    .filter(Boolean)
    .slice(0, 4);

  const vectorMatch =
    assistantText.match(BREACH_VECTOR_RE)?.[0] ||
    toolOutputs.match(HARD_MALWARE_OUTPUT_RE)?.[0] ||
    userQuery.match(BREACH_VECTOR_RE)?.[0] ||
    'Security Incident';

  const title = userQuery.trim().length > 10
    ? `Riwayat: ${userQuery.trim().slice(0, 90)}`
    : `Temuan Keamanan: ${vectorMatch}`;

  return recordSecurityIncident(
    hostMem,
    {
      title,
      vector: vectorMatch,
      indicators,
      checkCommands,
      status: 'monitoring',
    },
    now,
  );
}

export function findRelevantPlaybooks(
  hostMem: HostCopilotMemory,
  query: string,
  limit = 3,
): CachedStepPlaybook[] {
  const qTokens = tokenizeQuery(query);
  if (qTokens.length === 0 || hostMem.playbooks.length === 0) return [];

  const qSet = new Set(qTokens);
  const now = Date.now();
  const scored: { pb: CachedStepPlaybook; score: number }[] = [];

  for (const pb of hostMem.playbooks) {
    let overlap = 0;
    for (const kw of pb.keywords) {
      if (qSet.has(kw)) overlap += 1;
    }
    if (overlap === 0) continue;

    const ageDays = Math.max(0, (now - pb.lastUsedAt) / (1000 * 60 * 60 * 24));
    const recencyBoost = 1 / (1 + ageDays * 0.1);
    const freqBoost = Math.min(2, 1 + Math.log2(Math.max(1, pb.successCount)) * 0.35);
    const score = (overlap / qSet.size) * freqBoost * recencyBoost;
    scored.push({ pb, score });
  }

  scored.sort((a, b) => b.score - a.score);
  return scored.slice(0, limit).map((s) => s.pb);
}

/**
 * Format bounded Smart Prompt memory block for the active host.
 * Zero LLM calls; enforces `maxChars` so context stays lean.
 */
export function formatMemoryForPrompt(
  hostMem: HostCopilotMemory | null | undefined,
  query: string,
  lang = 'id',
  maxChars = 1600,
): MemoryPromptResult {
  if (!hostMem) {
    return { text: '', matchedPlaybooks: 0, matchedIncidents: 0, factCount: 0 };
  }

  const isId = lang === 'id';
  const playbooks = findRelevantPlaybooks(hostMem, query, 3);
  const securityRequested = isSecurityQuery(query);
  const incidents = securityRequested ? hostMem.incidents.slice(0, 5) : [];
  const facts = hostMem.facts.slice(0, 8);

  if (facts.length === 0 && playbooks.length === 0 && incidents.length === 0) {
    return { text: '', matchedPlaybooks: 0, matchedIncidents: 0, factCount: 0 };
  }

  const lines: string[] = [];
  lines.push(
    isId
      ? `### MEMORI & CACHE HOST (${hostMem.hostKey})`
      : `### HOST MEMORY & STEP CACHE (${hostMem.hostKey})`,
  );

  if (facts.length > 0) {
    lines.push(isId ? '- Fakta Environment:' : '- Environment Facts:');
    for (const f of facts) {
      lines.push(`  • [${f.category}] ${f.key}: ${f.value}`);
    }
  }

  if (incidents.length > 0) {
    lines.push(
      isId
        ? '- ⚠️ RIWAYAT INSIDEN KEAMANAN (WAJIB DICEK ULANG SECARA LIVE):'
        : '- ⚠️ PAST SECURITY INCIDENTS (MUST RE-VERIFY LIVE):',
    );
    for (const inc of incidents) {
      const ioc = inc.indicators.length ? ` | IOC: ${inc.indicators.join(', ')}` : '';
      const cmds = inc.checkCommands.length ? ` | Cek: ${inc.checkCommands.join(' ; ')}` : '';
      lines.push(`  • ${inc.title} (Vektor: ${inc.vector}${ioc}${cmds})`);
    }
  }

  if (playbooks.length > 0) {
    lines.push(
      isId
        ? '- Cache Langkah yang Pernah Berhasil (jadikan acuan agar cepat, tetap verifikasi live):'
        : '- Cached Successful Steps (use as shortcut, still verify live state):',
    );
    for (const pb of playbooks) {
      const cmdSummary = pb.steps.map((s) => s.commandOrQuery).join(' -> ');
      lines.push(`  • "${pb.intent}" (${pb.successCount}x): ${cmdSummary}`);
    }
  }

  let text = lines.join('\n');
  if (text.length > maxChars) {
    text = text.slice(0, maxChars - 3).trimEnd() + '...';
  }

  return {
    text,
    matchedPlaybooks: playbooks.length,
    matchedIncidents: incidents.length,
    factCount: facts.length,
  };
}
