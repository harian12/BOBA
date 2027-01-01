import test from 'node:test';
import assert from 'node:assert/strict';
import {
  FAIL2BAN_JAIL_PRESETS,
  getFail2banPreset,
  getFail2banPresetsByCategory,
} from '../app/utils/fail2banPresets.ts';
import {
  isValidJailName,
  isValidFilterName,
  isValidDuration,
  isValidPortSpec,
  isValidLogPath,
  validateIgnoreIpList,
  isValidConfigFilePath,
  isValidBackupFilename,
  isSafeBackupArchiveEntry,
  isIpCoveredByIgnoreList,
  parseIniSections,
  serializeDefaultConfigToJailLocal,
  serializeJailDropIn,
  buildFail2banStatusCommand,
  parseFail2banStatus,
  buildSaveDefaultConfigCommand,
  buildSaveJailConfigCommand,
  buildBanIpCommand,
  buildUnbanIpCommand,
  buildRegexTestCommand,
  parseRegexTestOutput,
  buildFail2banRestoreBackupCommand,
  parseFail2banBackupList,
  buildInstallFail2banScript,
  DEFAULT_FAIL2BAN_CONFIG,
} from '../app/utils/fail2banManager.ts';

test('all presets have unique names, valid identifiers, and Indonesian descriptions', () => {
  const names = new Set<string>();
  for (const preset of FAIL2BAN_JAIL_PRESETS) {
    assert.equal(names.has(preset.name), false, `Duplicate preset name: ${preset.name}`);
    names.add(preset.name);
    assert.equal(isValidJailName(preset.name), true);
    assert.equal(isValidFilterName(preset.filter), true);
    assert.equal(isValidPortSpec(preset.port), true);
    assert.equal(isValidDuration(preset.bantime), true);
    assert.equal(isValidDuration(preset.findtime), true);
    assert.ok(preset.description.length > 10);
    assert.ok(preset.threatExample.length > 10);
    assert.ok(preset.usageNote.length > 10);
  }
  assert.equal(getFail2banPreset('sshd')?.filter, 'sshd');
  assert.ok(getFail2banPresetsByCategory('web').length >= 8);
});

test('validates jail and filter names strictly', () => {
  assert.equal(isValidJailName('sshd'), true);
  assert.equal(isValidJailName('nginx-botsearch'), true);
  assert.equal(isValidJailName('my_app_01'), true);
  assert.equal(isValidJailName('DEFAULT'), false);
  assert.equal(isValidJailName('bad;name'), false);
  assert.equal(isValidJailName('../evil'), false);

  assert.equal(isValidFilterName('nginx-http-auth'), true);
  assert.equal(isValidFilterName('app.v1'), true);
  assert.equal(isValidFilterName('../sshd'), false);
  assert.equal(isValidFilterName('a/b'), false);
  assert.equal(isValidFilterName('-flag'), false);
});

test('validates durations, ports, logpaths, ignoreip, and config paths', () => {
  assert.equal(isValidDuration('10m'), true);
  assert.equal(isValidDuration('1h30m'), true);
  assert.equal(isValidDuration('3600'), true);
  assert.equal(isValidDuration('-1'), true);
  assert.equal(isValidDuration('0m'), false);
  assert.equal(isValidDuration('1h;rm -rf /'), false);

  assert.equal(isValidPortSpec('ssh'), true);
  assert.equal(isValidPortSpec('http,https'), true);
  assert.equal(isValidPortSpec('8000:8080'), true);
  assert.equal(isValidPortSpec('all'), true);
  assert.equal(isValidPortSpec('22;id'), false);

  assert.equal(isValidLogPath('/var/log/nginx/error.log'), true);
  assert.equal(isValidLogPath('/var/log/nginx/*error*.log'), true);
  assert.equal(isValidLogPath('relative.log'), false);
  assert.equal(isValidLogPath('/var/log/../etc/shadow'), false);
  assert.equal(isValidLogPath('/var/log/a.log;id'), false);

  assert.equal(validateIgnoreIpList('127.0.0.1/8 ::1 10.7.0.0/24 localhost').valid, true);
  assert.equal(validateIgnoreIpList('127.0.0.1 bad$(id)').valid, false);

  assert.equal(isValidConfigFilePath('/etc/fail2ban/jail.local'), true);
  assert.equal(isValidConfigFilePath('/etc/fail2ban/jail.d/99-boba-sshd.local'), true);
  assert.equal(isValidConfigFilePath('/etc/fail2ban/jail.conf'), false);
  assert.equal(isValidConfigFilePath('/etc/fail2ban/jail.d/../jail.conf'), false);
});

test('validates backup filename and archive entry path guard', () => {
  assert.equal(isValidBackupFilename('fail2ban-backup-20270101-120000.tar.gz'), true);
  assert.equal(isValidBackupFilename('../fail2ban-backup-1.tar.gz'), false);
  assert.equal(isValidBackupFilename('evil.tar.gz'), false);

  assert.equal(isSafeBackupArchiveEntry('fail2ban/'), true);
  assert.equal(isSafeBackupArchiveEntry('./fail2ban/jail.local'), true);
  assert.equal(isSafeBackupArchiveEntry('fail2ban-evil/pwn'), false);
  assert.equal(isSafeBackupArchiveEntry('/etc/passwd'), false);
  assert.equal(isSafeBackupArchiveEntry('fail2ban/../../etc/shadow'), false);
});

test('checks IP coverage in ignoreip list', () => {
  assert.equal(isIpCoveredByIgnoreList('10.7.0.4', '127.0.0.1/8 10.7.0.0/24'), true);
  assert.equal(isIpCoveredByIgnoreList('203.0.113.5', '127.0.0.1/8 203.0.113.5'), true);
  assert.equal(isIpCoveredByIgnoreList('203.0.113.6', '127.0.0.1/8 10.7.0.0/24'), false);
});

test('parses multi-line values and preserves manual sections when updating [DEFAULT]', () => {
  const existing = `[DEFAULT]
bantime = 10m
ignoreip = 127.0.0.1/8

[custom-manual]
enabled = true
port = 9000
filter = custom-app
logpath = /var/log/app.log
  /var/log/app-alt.log
`;
  const parsed = parseIniSections(existing);
  assert.ok(parsed['custom-manual']?.logpath?.includes('/var/log/app-alt.log'));

  const updated = serializeDefaultConfigToJailLocal(
    {
      ...DEFAULT_FAIL2BAN_CONFIG,
      bantime: '2h',
      findtime: '15m',
      maxretry: 4,
      ignoreip: '127.0.0.1/8 ::1 10.7.0.4',
      backend: 'systemd',
      banaction: 'ufw',
      bantimeIncrement: true,
      bantimeFactor: '2',
      bantimeMaxtime: '4w',
    },
    existing
  );

  assert.ok(updated.includes('bantime = 2h'));
  assert.ok(updated.includes('backend = systemd'));
  assert.ok(updated.includes('banaction = ufw'));
  assert.ok(updated.includes('bantime.increment = true'));
  assert.ok(updated.includes('[custom-manual]'));
  assert.ok(updated.includes('port = 9000'));
});

test('serializes jail drop-in cleanly', () => {
  const ini = serializeJailDropIn({
    name: 'nginx-botsearch',
    enabled: true,
    port: 'http,https',
    filter: 'nginx-botsearch',
    logpath: '/var/log/nginx/error.log',
    maxretry: 3,
    findtime: '10m',
    bantime: '2h',
  });
  assert.ok(ini.includes('[nginx-botsearch]'));
  assert.ok(ini.includes('enabled = true'));
  assert.ok(ini.includes('maxretry = 3'));
});

test('parses full fail2ban status output with override precedence', () => {
  const sample = `CLIENT_IP=203.0.113.10
INSTALLED=1
VERSION=Fail2Ban v1.0.2
SERVICE_STATE=active
LOG_BACKEND=systemd
BAN_ACTIONS=ufw iptables-nft iptables-multiport
===RUNTIME_START===
Status
|- Number of jail: 1
\`- Jail list: sshd
===JAIL_RUNTIME:sshd===
Status for the jail: sshd
|- Filter
|  |- Currently failed: 2
|  |- Total failed: 19
|  \`- Journal matches: _SYSTEMD_UNIT=ssh.service
\`- Actions
   |- Currently banned: 1
   |- Total banned: 7
   \`- Banned IP list: 198.51.100.25
===RUNTIME_END===
===CONFIG_FILES===
/etc/fail2ban/jail.local
/etc/fail2ban/jail.d/defaults-debian.conf
/etc/fail2ban/jail.d/99-boba-sshd.local
===CONFIG_CONTENTS===
---FILE:/etc/fail2ban/jail.d/defaults-debian.conf---
[sshd]
enabled = true
maxretry = 6
---FILE:/etc/fail2ban/jail.local---
[DEFAULT]
bantime = 30m
ignoreip = 127.0.0.1/8 ::1
banaction = ufw
---FILE:/etc/fail2ban/jail.d/99-boba-sshd.local---
[sshd]
enabled = true
maxretry = 3
port = 2222
===CONFIG_END===
===FILTERS_START===
sshd.conf
nginx-botsearch.conf
postgresql.local
===FILTERS_END===
===EXISTING_LOGS===
/var/log/nginx/error.log
===LOGS_END===
`;
  const parsed = parseFail2banStatus(sample);
  assert.equal(parsed.isInstalled, true);
  assert.equal(parsed.isActive, true);
  assert.equal(parsed.clientIp, '203.0.113.10');
  assert.equal(parsed.detectedLogBackend, 'systemd');
  assert.ok(parsed.availableBanActions.includes('ufw'));
  assert.deepEqual(parsed.runtimeJails[0]?.bannedIps, ['198.51.100.25']);
  assert.equal(parsed.defaultConfig.banaction, 'ufw');

  const sshd = parsed.configuredJails.find((j) => j.name === 'sshd');
  assert.equal(sshd?.maxretry, 3);
  assert.equal(sshd?.port, '2222');
  assert.equal(sshd?.isManagedByBoba, true);
  assert.equal(parsed.filters.find((f) => f.name === 'postgresql')?.hasLocal, true);
  assert.deepEqual(parsed.existingLogPaths, ['/var/log/nginx/error.log']);
});

test('parses not-installed status', () => {
  const parsed = parseFail2banStatus('CLIENT_IP=10.0.0.2\nINSTALLED=0\n');
  assert.equal(parsed.isInstalled, false);
  assert.equal(parsed.clientIp, '10.0.0.2');
});

test('command builders include rollback guard, sudo handling, and reject unsafe input', () => {
  const saveCmd = buildSaveJailConfigCommand(
    { name: 'sshd', enabled: true, port: '22', filter: 'sshd', maxretry: 4, findtime: '10m', bantime: '1h' },
    true,
    's3cret'
  );
  assert.ok(saveCmd.includes('99-boba-sshd.local'));
  assert.ok(saveCmd.includes('fail2ban-client -t'));
  assert.ok(saveCmd.includes('CONFIG_TEST_FAILED'));
  assert.ok(saveCmd.includes('base64 -d'));

  assert.throws(() => buildBanIpCommand('sshd', '1.2.3.4;id'));
  assert.throws(() => buildUnbanIpCommand('bad jail', '1.2.3.4'));
  assert.throws(() => buildSaveDefaultConfigCommand({ ...DEFAULT_FAIL2BAN_CONFIG, ignoreip: '1.2.3.4 $(whoami)' }, ''));
  assert.throws(() => buildFail2banRestoreBackupCommand('../escape.tar.gz'));

  const restoreCmd = buildFail2banRestoreBackupCommand('fail2ban-backup-20270101-120000.tar.gz', true);
  assert.ok(restoreCmd.includes('^fail2ban(\\/|$)'));
  assert.ok(restoreCmd.includes('ARCHIVE_INVALID'));
  assert.ok(buildInstallFail2banScript(true).includes('FAIL2BAN_INSTALLED_OK'));
  assert.ok(buildFail2banStatusCommand(true).includes('===CONFIG_CONTENTS==='));
  assert.ok(buildRegexTestCommand('systemd-journal', 'sshd', true).includes('systemd-journal'));
});

test('parses regex test output and backup list', () => {
  const regexOut = `
Results
=======
Failregex: 4 total
Ignoreregex: 1 total
Lines: 120 lines, 1 ignored, 4 matched, 115 missed
Matched lines:
Jan 01 12:00:00 host sshd[1]: Failed password for root from 203.0.113.9 port 4444 ssh2
`;
  const res = parseRegexTestOutput(regexOut);
  assert.equal(res.ok, true);
  assert.equal(res.totalLines, 120);
  assert.equal(res.matched, 4);
  assert.equal(res.ignored, 1);
  assert.equal(res.missed, 115);
  assert.equal(res.sampleMatches.length, 1);

  const lsOut = `-rw-r--r-- 1 root root 12K 2027-01-01 21:00 /var/backups/boba-fail2ban/fail2ban-backup-20270101-210000.tar.gz\n`;
  const backups = parseFail2banBackupList(lsOut);
  assert.deepEqual(backups, [
    {
      filename: 'fail2ban-backup-20270101-210000.tar.gz',
      size: '12K',
      createdAt: '2027-01-01 21:00',
    },
  ]);
});
