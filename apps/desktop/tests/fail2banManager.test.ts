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
  isValidLogPathList,
  normalizeLogPathLines,
  normalizeIniLines,
  validateIgnoreIpList,
  isValidConfigFilePath,
  isValidBackupFilename,
  isSafeBackupArchiveEntry,
  isIpCoveredByIgnoreList,
  parseIniSections,
  parseFail2banFilterPreview,
  serializeDefaultConfigToJailLocal,
  serializeJailDropIn,
  buildFail2banStatusCommand,
  parseFail2banStatus,
  buildSaveDefaultConfigCommand,
  buildSafeWriteConfigCommand,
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
  assert.equal(isValidLogPath('/var/log/a.log\n/var/log/b.log'), false);

  assert.equal(isValidLogPathList('/var/log/nginx/access.log\n/var/log/nginx/app.access.log'), true);
  assert.equal(isValidLogPathList('/var/log/nginx/access.log\r\n/var/log/nginx/app.access.log'), true);
  assert.equal(isValidLogPathList('/var/log/nginx/access.log /var/log/nginx/app.access.log %(sshd_log)s'), true);
  assert.equal(isValidLogPathList('/var/log/nginx/access.log\n/var/log/../etc/shadow'), false);
  assert.equal(isValidLogPathList('/var/log/nginx/access.log\n;id'), false);
  assert.equal(isValidLogPathList('   '), false);
  assert.equal(
    normalizeLogPathLines('  /var/log/nginx/a.log \r\n\r\n  /var/log/nginx/b.log   /var/log/nginx/c.log  '),
    '/var/log/nginx/a.log\n/var/log/nginx/b.log\n/var/log/nginx/c.log'
  );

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

test('all preset customFilterTemplate failregex lines include <HOST> and paths are accurate', () => {
  for (const preset of FAIL2BAN_JAIL_PRESETS) {
    if (!preset.customFilterTemplate) continue;
    const sec = parseIniSections(preset.customFilterTemplate);
    const failregex = sec['Definition']?.['failregex'] || '';
    const lines = failregex.split('\n').map((l) => l.trim()).filter(Boolean);
    assert.ok(lines.length > 0, `Preset ${preset.name} customFilterTemplate missing failregex`);
    for (const line of lines) {
      assert.ok(line.includes('<HOST>'), `Preset ${preset.name} failregex line missing <HOST>: ${line}`);
    }
  }
  const botsearch = getFail2banPreset('nginx-botsearch');
  assert.ok(botsearch?.logpathCandidates[0]?.includes('access.log'));
  const sshd = getFail2banPreset('sshd');
  assert.ok(sshd?.logpathCandidates.includes('/var/log/messages'));
});

test('validators, IPv6/localhost ignoreip, INI comments/case/unmodeled keys, safe write, regex & rollback', () => {
  assert.equal(isValidFilterName('sshd[mode=aggressive]'), true);
  assert.equal(isValidLogPath('%(sshd_log)s'), true);
  assert.equal(isValidDuration('1mo'), true);
  assert.equal(isValidDuration('1h 30m'), true);
  assert.equal(isValidDuration('0h0m'), false);
  assert.equal(validateIgnoreIpList('any').valid, false);
  assert.equal(validateIgnoreIpList(':::').valid, false);

  assert.equal(isIpCoveredByIgnoreList('127.0.0.1', 'localhost'), true);
  assert.equal(isIpCoveredByIgnoreList('::1', 'localhost'), true);
  assert.equal(isIpCoveredByIgnoreList('2001:db8::42', '2001:db8::/32'), true);
  assert.equal(isIpCoveredByIgnoreList('2001:db9::1', '2001:db8::/32'), false);
  assert.equal(isIpCoveredByIgnoreList('999.0.0.1', '999.0.0.0/24'), false);

  // INI inline comments & case-insensitive keys
  const parsedIni = parseIniSections(`
[DEFAULT]
MaxRetry = 7 # inline note
bantime = 2h ; semicolon note
[sshd]
Enabled = true # active
`);
  assert.equal(parsedIni['DEFAULT']?.['maxretry'], '7');
  assert.equal(parsedIni['DEFAULT']?.['bantime'], '2h');
  assert.equal(parsedIni['sshd']?.['enabled'], 'true');

  // Preserve unmodeled [DEFAULT] keys & preamble comments & re-indent multi-line values
  const existing = `# Custom server header\n[DEFAULT]\nusedns = warn\nallowipv6 = auto\nloglevel = INFO\nbantime = 10m\n[my-custom]\nenabled = true\n`;
  const updated = serializeDefaultConfigToJailLocal(
    { ...DEFAULT_FAIL2BAN_CONFIG, ignoreip: '127.0.0.1/8\n::1' },
    existing,
  );
  assert.ok(updated.includes('# Custom server header'));
  assert.ok(updated.includes('usedns = warn'));
  assert.ok(updated.includes('allowipv6 = auto'));
  assert.ok(updated.includes('loglevel = INFO'));
  assert.ok(updated.includes('ignoreip = 127.0.0.1/8\n    ::1'));
  assert.ok(updated.includes('[my-custom]'));
  assert.throws(() =>
    serializeDefaultConfigToJailLocal({ ...DEFAULT_FAIL2BAN_CONFIG, destemail: 'a@b.com\nevil = 1' })
  );

  // Multi-line drop-in re-indentation & empty first line parsing
  const emptyFirst = parseIniSections(`[nginx-multi]\nlogpath =\n    /var/log/nginx/a.log\n    /var/log/nginx/b.log\n`);
  assert.equal(emptyFirst['nginx-multi']?.['logpath'], '/var/log/nginx/a.log\n/var/log/nginx/b.log');

  const dropin = serializeJailDropIn({
    name: 'nginx-multi',
    enabled: true,
    logpath: '/var/log/nginx/a.log\n\n/var/log/nginx/b.log',
    ignoreip: '127.0.0.1/8\n\n10.7.0.0/24',
    action: '%(action_mwl)s\n\ncloudflare',
  });
  assert.ok(dropin.includes('logpath = /var/log/nginx/a.log\n    /var/log/nginx/b.log'));
  assert.ok(dropin.includes('ignoreip = 127.0.0.1/8\n    10.7.0.0/24'));
  assert.ok(dropin.includes('action = %(action_mwl)s\n    cloudflare'));
  assert.equal(dropin.includes('\n    \n'), false);
  assert.equal(normalizeIniLines('  a \r\n\r\n  b  '), 'a\nb');

  // buildSaveJailConfigCommand accepts multi-line logpath cleanly
  const multiSaveCmd = buildSaveJailConfigCommand(
    {
      name: 'nginx-multi',
      enabled: true,
      port: 'http,https',
      filter: 'nginx-botsearch',
      logpath: '/var/log/nginx/access.log\n/var/log/nginx/santara-service-api.access.log',
    },
    false
  );
  assert.ok(multiSaveCmd.includes('CONFIG_SAVED_OK'));

  // Safe write uses set -e and && chaining
  const writeCmd = buildSafeWriteConfigCommand('/etc/fail2ban/jail.local', '[DEFAULT]\n', false);
  assert.ok(writeCmd.startsWith('set -e && '));
  assert.ok(writeCmd.includes('CONFIG_WRITE_FAILED'));
  assert.ok(writeCmd.includes('CONFIG_SAVED_OK'));

  // Regex test prefers .local even if .conf exists, and ignores [error] inside matched log lines
  const regexCmd = buildRegexTestCommand('/var/log/nginx/error.log', 'nginx-forbidden', false);
  assert.ok(regexCmd.includes('if test -f'));
  assert.equal(regexCmd.includes('&& ! test -f'), false);
  const parsedRx = parseRegexTestOutput(`
Results
=======
Failregex: 1 total
Lines: 10 lines, 0 ignored, 1 matched, 9 missed
Matched lines:
2027/01/01 12:00:00 [error] 123#123: *1 access forbidden by rule, client: 203.0.113.5,
`);
  assert.equal(parsedRx.ok, true);
  assert.equal(parsedRx.matched, 1);

  // BusyBox/POSIX ls -lh backup list parsing
  const busyboxLs = `-rw-r--r-- 1 root root 12.4K Jan  2 14:00 /var/backups/boba-fail2ban/fail2ban-backup-20270102-140000.tar.gz\n`;
  const bbBackups = parseFail2banBackupList(busyboxLs);
  assert.deepEqual(bbBackups, [
    {
      filename: 'fail2ban-backup-20270102-140000.tar.gz',
      size: '12.4K',
      createdAt: 'Jan 2 14:00',
    },
  ]);

  // Restore command validates tar entry types & performs pre-restore rollback snapshot
  const restoreCmd = buildFail2banRestoreBackupCommand('fail2ban-backup-20270102-140000.tar.gz', false);
  assert.ok(restoreCmd.includes('tar -tvzf'));
  assert.ok(restoreCmd.includes('.boba-pre-restore-'));
  assert.ok(restoreCmd.includes('BACKUP_RESTORED_OK'));
});

test('parseFail2banFilterPreview parses multi-line regexes without stripping inline # or ;', () => {
  const sample = `[INCLUDES]
before = common.conf
after = nginx-extra.local

[Definition]
# Comment line should be ignored
; Semicolon comment line should be ignored
prefregex = ^<HOST> .* "(?:GET|POST) <F-CONTENT>.*</F-CONTENT>
failregex =
    ^<HOST> -.*"(?:GET|POST) /\\.env(?:[/?#\\s]|$).*$
    ^<HOST> -.*"(?:GET|POST) /\\.git(?:[/?#\\s]|$).*$
    ^<HOST> -.*php://filter.*$
    ^<HOST> -.*\\.(?:\\.|%2e)/(?:\\.|%2e).*$ ;keep-me #keep-hash
ignoreregex = ^<HOST> -.*"/healthz".*$
datepattern = {^LN-BEG}%%d/%%b/%%Y:%%H:%%M:%%S
`;
  const preview = parseFail2banFilterPreview(sample);
  assert.deepEqual(preview.includesBefore, ['common.conf']);
  assert.deepEqual(preview.includesAfter, ['nginx-extra.local']);
  assert.equal(preview.failregex.length, 4);
  assert.ok(preview.failregex[0]!.includes('\\.env'));
  assert.ok(preview.failregex[1]!.includes('\\.git'));
  assert.ok(preview.failregex[2]!.includes('php://filter'));
  assert.ok(preview.failregex[3]!.includes(';keep-me #keep-hash'));
  assert.deepEqual(preview.ignoreregex, ['^<HOST> -.*"/healthz".*$']);
  assert.ok(preview.prefregex.includes('<F-CONTENT>'));
  assert.equal(preview.datepattern, '{^LN-BEG}%%d/%%b/%%Y:%%H:%%M:%%S');
  assert.equal(preview.rawContent.includes('# Comment line should be ignored'), true);
});
