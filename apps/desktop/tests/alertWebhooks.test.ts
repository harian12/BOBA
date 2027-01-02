import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import {
  isValidTelegramChatId,
  isValidWebhookSecret,
  escapeTelegramHtml,
  formatWebhookPayload,
  shouldDispatchLevel,
  validateWatcherConfig,
  buildWatcherScript,
  buildWatcherInstallCommand,
  parseWatcherStatus,
  type ServerWatcherConfig,
} from '../app/utils/alertWebhooks.ts';

const baseWatcher: ServerWatcherConfig = {
  enabled: true,
  intervalMinutes: 5,
  cooldownMinutes: 60,
  remindHours: 6,
  diskWarnPercent: 85,
  ramWarnPercent: 90,
  cpuWarnPercent: 90,
  loadRatioWarn: 1.5,
  watchedServices: ['nginx', 'fail2ban'],
  watchedContainers: ['api_prod'],
  sslDomains: ['example.com'],
  sslWarnDays: 14,
  fail2banSpikeThreshold: 0,
  channelKind: 'telegram',
  telegramChatId: '-1001234567890',
};

describe('alertWebhooks formatters, validators, and watcher scripts', () => {
  it('validates telegram chat id, webhook secrets, and escapes HTML', () => {
    assert.equal(isValidTelegramChatId('-1001234567890'), true);
    assert.equal(isValidTelegramChatId('bad_id'), false);
    assert.equal(isValidWebhookSecret('telegram', '12345:AAH_token'), null);
    assert.ok(isValidWebhookSecret('discord', 'http://discord.com/api/webhooks/1/2'));
    assert.equal(isValidWebhookSecret('discord', 'https://discord.com/api/webhooks/1/2'), null);
    assert.ok(isValidWebhookSecret('generic', 'https://example.com/hook?x="bad"'));
    assert.ok(isValidWebhookSecret('generic', 'https://example.com/hook\\bad'));
    assert.equal(isValidWebhookSecret('generic', 'http://127.0.0.1:8080/hook'), null);
    assert.equal(escapeTelegramHtml('<b>x & y</b>'), '&lt;b&gt;x &amp; y&lt;/b&gt;');
  });

  it('formats Telegram, Discord (<= 2000 char), Slack, and Generic payloads', () => {
    const longBody = 'A'.repeat(2500);
    const tg = JSON.parse(formatWebhookPayload('telegram', {
      hostTitle: 'prod-1',
      kind: 'escalation',
      level: 'critical',
      title: 'CPU <kritis>',
      body: 'CPU 99%',
      timestampIso: '2027-01-02T10:00:00Z',
    }));
    assert.equal(tg.parse_mode, 'HTML');
    assert.ok(tg.text.includes('&lt;kritis&gt;'));

    const dc = JSON.parse(formatWebhookPayload('discord', {
      hostTitle: 'prod-1',
      kind: 'escalation',
      level: 'high',
      title: 'Disk',
      body: longBody,
      timestampIso: '2027-01-02T10:00:00Z',
    }));
    assert.ok(dc.embeds[0].description.length <= 1900);

    assert.equal(shouldDispatchLevel('warn', 'high', 'escalation', true), false);
    assert.equal(shouldDispatchLevel('high', 'high', 'escalation', true), true);
    assert.equal(shouldDispatchLevel('ok', 'critical', 'recovery', true), true);
    assert.equal(shouldDispatchLevel('ok', 'critical', 'recovery', false), false);
  });

  it('generates valid POSIX watcher script using curl -K - and 0600 secret.env', () => {
    assert.deepEqual(validateWatcherConfig(baseWatcher, '12345:AAH_secret'), []);
    assert.ok(validateWatcherConfig({ ...baseWatcher, watchedServices: ['bad;rm'] }).length > 0);
    assert.ok(validateWatcherConfig({ ...baseWatcher, cpuWarnPercent: 150 }).length > 0);

    const script = buildWatcherScript(baseWatcher);
    execFileSync('bash', ['-n'], { input: script });
    assert.ok(script.includes('curl -sS --max-time 10 -K -'));
    assert.ok(script.includes('_safe_url='));
    assert.ok(script.includes('timeout -t 5'));
    assert.ok(script.includes('umask 077'));
    assert.ok(script.includes('flock -n'));

    const install = buildWatcherInstallCommand(baseWatcher, '12345:SUPERSECRET', true);
    execFileSync('bash', ['-n'], { input: install });
    assert.ok(install.includes('command -v base64'));
    assert.ok(install.includes('trap _boba_wh_cleanup EXIT INT TERM'));
    assert.ok(!install.includes('SUPERSECRET'), 'Secret must be base64-staged into 0600 file');

    const st = parseWatcherStatus('INSTALLED=1\nENABLED=1\nCRON=*/5 * * * * root /usr/local/lib/boba-watcher/watch.sh\nCURL=1\nOPENSSL=1\nJQ=0\nFLOCK=1\nLAST_RUN=2027-01-02T10:00:00Z\n---LOG---\nALERT: test');
    assert.equal(st.installed, true);
    assert.equal(st.enabled, true);
    assert.equal(st.hasCurl, true);
    assert.equal(st.recentLog, 'ALERT: test');
  });
});
