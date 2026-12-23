import test from 'node:test';
import assert from 'node:assert/strict';
import {
  shellQuote,
  shellQuotePath,
  isValidHostOrIp,
  splitHostPort,
  isValidCidrOrIp,
  isValidUfwPortSpec,
  isValidUfwAction,
  isValidUfwProto,
  isValidHttpUrl,
  isValidDnsType,
  isValidDockerRef,
  isValidWgPublicKey,
  isValidWgCidr,
  isValidPeerName,
  isValidOctalMode,
  isValidArchiveName,
  isValidLinuxUsername,
  isValidSystemdUnitSafe,
} from '../app/utils/shellSafe.ts';
import { isValidCronSchedule, parseCrontabDocument, serializeCrontab, describeCronSchedule } from '../app/utils/cronParser.ts';
import { buildUfwCommand, parseUfwStatus } from '../app/utils/firewallParser.ts';
import { buildDeletePeerCommand, buildPeerLogsCommand, parseWireguardStatus } from '../app/utils/wireguardManager.ts';
import { parseSecurityAuditOutput } from '../app/utils/securityAuditor.ts';
import { buildKillSetupCommand, getPackageUninstallCommand, getPackageUpdateCommand } from '../app/utils/installerDefinitions.ts';
import { buildLogCommand, buildLogCommandWithSudo, buildLogExistsCommand } from '../app/utils/appsParser.ts';
import { splitSqlStatements, formatSql, getSqlSuggestions } from '../app/utils/dbmsSql.ts';

test('shellQuote escapes single quotes safely', () => {
  assert.equal(shellQuote("it's; rm -rf /"), "'it'\\''s; rm -rf /'");
  assert.equal(shellQuote('simple'), "'simple'");
});

test('shellQuotePath keeps leading ~ expandable', () => {
  assert.equal(shellQuotePath('~'), '"$HOME"');
  assert.equal(shellQuotePath('~/.pm2/logs/app-out.log'), '"$HOME/"\'.pm2/logs/app-out.log\'');
  assert.equal(shellQuotePath("/var/log/a'b.log"), "'/var/log/a'\\''b.log'");
});

test('validators reject injection attempts and invalid formats', () => {
  assert.equal(isValidHostOrIp('example.com'), true);
  assert.equal(isValidHostOrIp('192.168.1.1'), true);
  assert.equal(isValidHostOrIp('[::1]'), true);
  assert.equal(isValidHostOrIp('-f'), false);
  assert.equal(isValidHostOrIp('a;id'), false);
  assert.equal(isValidHostOrIp('a$(whoami)'), false);

  assert.deepEqual(splitHostPort('[::1]:8443'), { host: '::1', port: '8443' });
  assert.deepEqual(splitHostPort('example.com'), { host: 'example.com', port: '443' });
  assert.equal(splitHostPort('bad;host:443'), null);

  assert.equal(isValidCidrOrIp('10.0.0.0/24'), true);
  assert.equal(isValidCidrOrIp('999.0.0.1'), false);
  assert.equal(isValidCidrOrIp('1.2.3.4;id'), false);

  assert.equal(isValidUfwPortSpec('443'), true);
  assert.equal(isValidUfwPortSpec('8000:8080/tcp'), true);
  assert.equal(isValidUfwPortSpec('70000'), false);
  assert.equal(isValidUfwPortSpec('80;id'), false);
  assert.equal(isValidUfwAction('allow'), true);
  assert.equal(isValidUfwAction('drop'), false);
  assert.equal(isValidUfwProto('tcp'), true);
  assert.equal(isValidUfwProto('icmp'), false);

  assert.equal(isValidHttpUrl('https://example.com/health'), true);
  assert.equal(isValidHttpUrl('file:///etc/passwd'), false);
  assert.equal(isValidDnsType('AAAA'), true);
  assert.equal(isValidDnsType('A;id'), false);

  assert.equal(isValidDockerRef('my_app-1'), true);
  assert.equal(isValidDockerRef('--rm'), false);
  assert.equal(isValidDockerRef('app;id'), false);

  const validKey = 'A'.repeat(43) + '=';
  assert.equal(isValidWgPublicKey(validKey), true);
  assert.equal(isValidWgPublicKey('bad"key'), false);
  assert.equal(isValidWgCidr('10.99.0.2/32'), true);
  assert.equal(isValidWgCidr('10.99.0.2'), false);
  assert.equal(isValidPeerName('laptop_01'), true);
  assert.equal(isValidPeerName('../evil'), false);

  assert.equal(isValidOctalMode('0644'), true);
  assert.equal(isValidOctalMode('755'), true);
  assert.equal(isValidOctalMode('789'), false);
  assert.equal(isValidArchiveName('backup.tar.gz'), true);
  assert.equal(isValidArchiveName('../evil.tar.gz'), false);
  assert.equal(isValidArchiveName('-rf.tar.gz'), false);

  assert.equal(isValidLinuxUsername('www-data'), true);
  assert.equal(isValidLinuxUsername('root;id'), false);
  assert.equal(isValidSystemdUnitSafe('nginx.service'), true);
  assert.equal(isValidSystemdUnitSafe('-bad'), false);
  assert.equal(isValidSystemdUnitSafe('a\\b'), false);
});

test('cronParser rejects 5-word prose comments and preserves env vars', () => {
  assert.equal(isValidCronSchedule('this is a normal comment'), false);
  assert.equal(isValidCronSchedule('*/5 * * * *'), true);
  assert.equal(isValidCronSchedule('0 2 * * 7'), true);
  assert.ok(describeCronSchedule('0 2 * * 7').includes('Minggu'));

  const raw = [
    '# header note',
    'SHELL=/bin/bash',
    'PATH=/usr/local/bin:/usr/bin',
    'MAILTO=""',
    '0 3 * * * /usr/local/bin/backup.sh',
    '# disabled job note',
    '# 30 4 * * * /usr/local/bin/clean.sh',
  ].join('\r\n');
  const doc = parseCrontabDocument(raw, 'user');
  assert.deepEqual(doc.envLines, ['SHELL=/bin/bash', 'PATH=/usr/local/bin:/usr/bin', 'MAILTO=""']);
  assert.equal(doc.jobs.length, 2);
  assert.equal(doc.jobs[1]?.enabled, false);
  const out = serializeCrontab(doc.jobs, doc.envLines, doc.headerComments);
  assert.ok(out.includes('SHELL=/bin/bash'));
  assert.ok(out.includes('# header note'));
});

test('firewallParser places --force before subcommand and parses FWD rules', () => {
  assert.equal(buildUfwCommand('enable', '', true, true), 'sudo ufw --force enable');
  assert.equal(buildUfwCommand('delete', 3, true, true), 'sudo ufw --force delete 3');
  assert.throws(() => buildUfwCommand('delete', '3; id', true, true));

  assert.equal(parseUfwStatus('').type, 'none');
  const status = parseUfwStatus('Status: active\n[ 1] 80/tcp ALLOW FWD Anywhere');
  assert.equal(status.rules[0]?.direction, 'FWD');
});

test('wireguardManager validates keys, guards wg0.conf, and fixes week handshake', () => {
  const pubKey = 'B'.repeat(43) + '=';
  assert.throws(() => buildDeletePeerCommand('bad"key', 'peer', true));
  assert.throws(() => buildPeerLogsCommand('bad"key', true));
  const del = buildDeletePeerCommand(pubKey, 'Interface', true);
  assert.ok(del.includes("grep -q '^\\[Interface\\]'"));
  assert.ok(!del.includes('index($0, name)'));

  const raw = `
---WG_CHECK_START---
INSTALLED=true
interface: wg0
peer: ${pubKey}
  latest handshake: 1 week, 2 minutes ago
---WG_CONF_START---
---WG_CHECK_END---
`;
  const parsed = parseWireguardStatus(raw);
  assert.ok(!parsed.peers[0]?.isActive);
});

test('securityAuditor never emits prose as remediationCmd', () => {
  const raw = `
===BOBA_SECTION:SSH===
permitrootlogin no
passwordauthentication no
===BOBA_SECTION:FIREWALL===
firewall_type:ufw
firewall_status:active
tcp LISTEN 0 128 0.0.0.0:5432 0.0.0.0:*
===BOBA_SECTION:AUTH===
shadow_unreadable:yes
fail2ban:active
===BOBA_SECTION:SYSTEM===
reboot_required:no
auto_updates:yes
tcp_syncookies:1
`;
  const report = parseSecurityAuditOutput(raw);
  const dbItem = report.items.find((i) => i.id === 'db_port_exposure');
  assert.equal(dbItem?.status, 'fail');
  assert.equal(dbItem?.remediationCmd, 'sudo ufw deny 5432');
  const emptyPw = report.items.find((i) => i.id === 'empty_passwords');
  assert.equal(emptyPw?.status, 'warn');
});

test('installerDefinitions & appsParser safety checks', () => {
  const cmd = buildKillSetupCommand();
  assert.ok(!cmd.includes('"frontend"'));
  assert.ok(cmd.includes('[b]oba-setup'));

  const upd = getPackageUpdateCommand({ id: 'git', checkCmd: 'git' } as any, { family: 'unknown', id: 'x', name: 'x', version: '' } as any);
  assert.ok(!upd.includes('apt-get'));
  assert.ok(upd.includes('exit 1'));

  const c = getPackageUninstallCommand({ id: 'composer', checkCmd: 'composer' } as any, { family: 'debian', id: 'ubuntu', name: 'u', version: '' } as any);
  assert.ok(c.includes('rm -rf "$HOME/.config/composer"'));

  const logCmd = buildLogCommand({ kind: 'file', name: '~/.pm2/logs/app-out.log' }, 100, true);
  assert.ok(logCmd.includes("~/.pm2/logs/app-out.log".replace('.pm2/logs/app-out.log', "'.pm2/logs/app-out.log'")));
  assert.ok(buildLogCommandWithSudo({ kind: 'docker', name: 'web' }, 50, false, true).includes('sudo -n '));
  assert.ok(buildLogExistsCommand('~/.pm2/logs/a.log', true).includes('sudo -n test -f'));
});

test('dbmsSql enhancements: splitSqlStatements, formatSql, getSqlSuggestions', () => {
  const sql = "ALTER TABLE t ADD COLUMN s VARCHAR(20) DEFAULT 'a;b'; -- c;d\nALTER TABLE t ADD COLUMN x INT;";
  assert.deepEqual(splitSqlStatements(sql), [
    "ALTER TABLE t ADD COLUMN s VARCHAR(20) DEFAULT 'a;b'",
    "-- c;d\nALTER TABLE t ADD COLUMN x INT",
  ]);

  const out = formatSql("SELECT 'a AND b FROM c' FROM users WHERE id = 1");
  assert.ok(out.includes("'a AND b FROM c'"));

  const text = 'SHOW TABLES; SHOW ';
  const suggestions = getSqlSuggestions({
    textBeforeCursor: text,
    engine: 'mysql',
    tables: ['users'],
    columns: ['id'],
    allowEmpty: true,
  });
  const idxItem = suggestions.find((s) => s.value === 'SHOW INDEXES');
  assert.ok(idxItem);
  assert.equal(idxItem!.replaceStart, text.indexOf('SHOW ', 12));
});
