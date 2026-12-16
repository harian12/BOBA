import test from 'node:test';
import assert from 'node:assert/strict';
import {
  createEmptyHostMemory,
  deleteHostMemoryItem,
  extractFactsFromToolOutputs,
  extractSecurityIncidentFromTurn,
  findRelevantPlaybooks,
  flushCopilotMemory,
  formatMemoryForPrompt,
  isSecurityQuery,
  loadCopilotMemory,
  markIncidentsChecked,
  normalizeHostKey,
  recordSecurityIncident,
  recordSuccessfulPlaybook,
  sanitizeMemoryText,
  scheduleCopilotMemorySave,
} from '../app/utils/aiMemoryCache.ts';
import type { AiToolCall } from '../app/types/index.ts';
import type { LocalStateBridge } from '../app/utils/chatArchive.ts';

test('normalizeHostKey normalizes case and whitespace consistently across sessions', () => {
  assert.equal(normalizeHostKey('  192.168.1.50  '), '192.168.1.50');
  assert.equal(normalizeHostKey('PROD-API.Example.COM'), 'prod-api.example.com');
  assert.equal(normalizeHostKey('   '), null);
  assert.equal(normalizeHostKey(null), null);
});

test('sanitizeMemoryText redacts tokens, passwords, and private keys', () => {
  const dirty = 'curl -H "Authorization: Bearer secret_abc_123" && export password=supersecret && ghp_1234567890abcdefghij';
  const cleaned = sanitizeMemoryText(dirty);
  assert.equal(cleaned.includes('secret_abc_123'), false);
  assert.equal(cleaned.includes('supersecret'), false);
  assert.equal(cleaned.includes('ghp_1234567890abcdefghij'), false);
});

test('recordSuccessfulPlaybook filters rejected/soft-error steps, avoids prefix duplicates via sourceMessageId, and supports ID<->EN synonyms', () => {
  const mem = createEmptyHostMemory('10.0.0.10');
  const step1: AiToolCall = {
    id: 'tc1',
    name: 'exec_command',
    args: { command: 'systemctl status nginx --no-pager' },
    status: 'completed',
    result: 'active (running)',
  };
  const softErrStep: AiToolCall = {
    id: 'tc_err',
    name: 'exec_command',
    args: { command: 'nginxx -t' },
    status: 'completed',
    result: 'bash: nginxx: command not found',
  };
  const rejectedStep: AiToolCall = {
    id: 'tc2',
    name: 'exec_command',
    args: { command: 'rm -rf /bad' },
    status: 'rejected',
  };
  const step2: AiToolCall = {
    id: 'tc3',
    name: 'exec_command',
    args: { command: 'ss -tulpn | grep 8082' },
    status: 'completed',
    result: 'LISTEN 0 511 *:8082',
  };

  // First checkpoint during a multi-step turn with sourceMessageId
  const pb1 = recordSuccessfulPlaybook(mem, 'check nginx service and port 8082', [step1, softErrStep, rejectedStep], 1000, 'msg_user_1');
  assert.ok(pb1);
  assert.equal(pb1.steps.length, 1);
  assert.equal(pb1.steps[0]?.commandOrQuery, 'systemctl status nginx --no-pager');

  // Turn completes with step2 using same sourceMessageId -> updates in place, no partial-prefix duplicate!
  const pbUpdated = recordSuccessfulPlaybook(mem, 'check nginx service and port 8082', [step1, softErrStep, step2], 2000, 'msg_user_1');
  assert.ok(pbUpdated);
  assert.equal(mem.playbooks.length, 1);
  assert.equal(pbUpdated.steps.length, 2);
  assert.equal(pbUpdated.successCount, 1);

  // Repeating identical command sequence in a NEW user turn increments successCount
  const pbRepeat = recordSuccessfulPlaybook(mem, 'periksa layanan nginx port 8082 lagi', [step1, step2], 3000, 'msg_user_2');
  assert.ok(pbRepeat);
  assert.equal(mem.playbooks.length, 1);
  assert.equal(mem.playbooks[0]?.successCount, 2);

  // Cross-language ID <-> EN query matching ("layanan" -> "service")
  const hits = findRelevantPlaybooks(mem, 'kenapa layanan nginx bermasalah');
  assert.equal(hits.length, 1);
  assert.equal(hits[0]?.id, pb1.id);
});

test('extractFactsFromToolOutputs captures OS, services, databases, firewall, and paths', () => {
  const mem = createEmptyHostMemory('10.0.0.10');
  extractFactsFromToolOutputs(mem, [
    {
      id: 'tc_os',
      name: 'exec_command',
      args: { command: 'cat /etc/os-release' },
      status: 'completed',
      result: 'NAME="Ubuntu"\nPRETTY_NAME="Ubuntu 22.04.4 LTS"\n',
    },
    {
      id: 'tc_ng',
      name: 'exec_command',
      args: { command: 'systemctl status nginx' },
      status: 'completed',
      result: 'nginx.service - A high performance web server\nActive: active (running)',
    },
    {
      id: 'tc_pg',
      name: 'exec_command',
      args: { command: 'systemctl status postgresql' },
      status: 'completed',
      result: 'postgresql.service - PostgreSQL\nActive: active (running)',
    },
    {
      id: 'tc_ufw',
      name: 'exec_command',
      args: { command: 'ufw status' },
      status: 'completed',
      result: 'Status: active\n22/tcp ALLOW Anywhere',
    },
    {
      id: 'tc_path',
      name: 'exec_command',
      args: { command: 'ls /var/www/boba-app' },
      status: 'completed',
      result: '/var/www/boba-app/index.js',
    },
  ]);

  assert.ok(mem.facts.some((f) => f.category === 'os' && f.value.includes('Ubuntu 22.04.4 LTS')));
  assert.ok(mem.facts.some((f) => f.category === 'service' && f.key === 'nginx'));
  assert.ok(mem.facts.some((f) => f.category === 'database' && f.key === 'postgresql'));
  assert.ok(mem.facts.some((f) => f.category === 'network' && f.key === 'ufw'));
  assert.ok(mem.facts.some((f) => f.category === 'path' && f.value === '/var/www/boba-app'));
});

test('extractSecurityIncidentFromTurn avoids false positives on clean security checks', () => {
  const mem = createEmptyHostMemory('10.0.0.20');

  const falsePositive = extractSecurityIncidentFromTurn(
    mem,
    'tolong cek apakah ada backdoor atau cryptominer di server ini?',
    'Sudah diperiksa menyeluruh. Tidak ditemukan backdoor, cryptominer, maupun proses mencurigakan. Server aman.',
    [
      {
        id: 'tc_clean',
        name: 'exec_command',
        args: { command: 'ps aux' },
        status: 'completed',
        result: 'root 1 /sbin/init\nwww-data 42 nginx: worker process',
      },
    ],
  );
  assert.equal(falsePositive, null);
  assert.equal(mem.incidents.length, 0);
});

test('security incidents are extracted on confirmed breach/report, marked checked, and injected only on security prompts', () => {
  const mem = createEmptyHostMemory('10.0.0.10');
  assert.equal(isSecurityQuery('tolong cek keamanan server ini'), true);
  assert.equal(isSecurityQuery('cek disk usage df -h'), false);

  const inc = extractSecurityIncidentFromTurn(
    mem,
    'server ini pernah kena hack xmrig di /tmp/.x',
    'Ditemukan binary cryptominer xmrig di /tmp/.x dan cron mencurigakan /etc/cron.d/sysupdate.',
    [
      {
        id: 'tc_sec',
        name: 'exec_command',
        args: { command: 'ps aux | grep -i xmrig' },
        status: 'completed',
        result: 'root 1234 /tmp/.x',
      },
    ],
    5000,
  );
  assert.ok(inc);
  assert.ok(inc.indicators.includes('/tmp/.x'));
  assert.ok(inc.indicators.includes('/etc/cron.d/sysupdate'));

  // Non-security query should NOT inject incident block
  const normalPrompt = formatMemoryForPrompt(mem, 'cek penggunaan disk', 'id');
  assert.equal(normalPrompt.matchedIncidents, 0);

  // Security query MUST inject past incident block and IOCs
  const secPrompt = formatMemoryForPrompt(mem, 'cek keamanan server sekarang apakah aman', 'id', 1200);
  assert.equal(secPrompt.matchedIncidents, 1);
  assert.ok(secPrompt.text.includes('RIWAYAT INSIDEN KEAMANAN'));
  assert.ok(secPrompt.text.includes('/tmp/.x'));
  assert.ok(secPrompt.text.length <= 1200);

  // Marking incidents checked updates lastCheckedAt
  markIncidentsChecked(mem, 9000);
  assert.equal(mem.incidents[0]?.lastCheckedAt, 9000);

  // Per-item deletion removes only the targeted entry
  assert.equal(deleteHostMemoryItem(mem, 'incident', inc.id), true);
  assert.equal(mem.incidents.length, 0);
});

test('loadCopilotMemory and flushCopilotMemory persist cleanly through LocalStateBridge', async () => {
  const files = new Map<string, string>();
  const bridge: LocalStateBridge = {
    async localStateLoad(rel) {
      return files.get(rel) ?? '';
    },
    async localStateSave(rel, content) {
      files.set(rel, content);
    },
  };

  const mem = createEmptyHostMemory('db.internal.local');
  recordSecurityIncident(mem, {
    title: 'SSH Brute Force & Unauthorized Key',
    vector: 'authorized_keys',
    indicators: ['/root/.ssh/authorized_keys'],
    checkCommands: ['cat /root/.ssh/authorized_keys'],
  });

  scheduleCopilotMemorySave({ version: 1, hosts: { 'db.internal.local': mem } }, bridge);
  await flushCopilotMemory(bridge);

  const loaded = await loadCopilotMemory(bridge);
  assert.ok(loaded.hosts['db.internal.local']);
  assert.equal(loaded.hosts['db.internal.local']?.incidents.length, 1);
});
