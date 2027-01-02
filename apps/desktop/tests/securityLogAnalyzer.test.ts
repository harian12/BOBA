import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import {
  buildSecurityLogCollectCommand,
  parseSshAuthLine,
  parseWebAccessLine,
  parseWebErrorLine,
  parseFail2banLogLine,
  parseKernelEventLine,
  analyzeSecurityLogs,
  isIpInCidr,
  isProtectedFromBlock,
  redactQuerySecrets,
  exportSecurityReportCsv,
  buildQuickBanFail2banCommand,
  buildQuickUfwDenyCommand,
  buildAiSecurityAnalysisPrompt,
} from '../app/utils/securityLogAnalyzer.ts';

describe('securityLogAnalyzer parsers and correlators', () => {
  const nowMs = Date.parse('2027-01-02T15:00:00Z');

  it('parses classic syslog and ISO SSH auth failures & accepted logins (IPv4 and IPv6)', () => {
    const f1 = parseSshAuthLine('2027-01-02T14:10:00+00:00 srv sshd[123]: Failed password for invalid user admin from 203.0.113.5 port 51234 ssh2', nowMs);
    assert.ok(f1);
    assert.equal(f1.action, 'invalid_user');
    assert.equal(f1.ip, '203.0.113.5');
    assert.equal(f1.username, 'admin');

    const f2 = parseSshAuthLine('Jan  2 14:15:00 srv sshd[124]: Failed password for root from 2001:db8::42 port 40000 ssh2', nowMs);
    assert.ok(f2);
    assert.equal(f2.ip, '2001:db8::42');
    assert.equal(f2.action, 'ssh_failed');

    const okPw = parseSshAuthLine('Jan  2 14:20:00 srv sshd[125]: Accepted password for deploy from 198.51.100.9 port 33222 ssh2', nowMs);
    assert.ok(okPw);
    assert.equal(okPw.action, 'ssh_accepted');
    assert.equal(okPw.severity, 'medium');

    const okKey = parseSshAuthLine('Jan  2 14:25:00 srv sshd[126]: Accepted publickey for deploy from 198.51.100.10 port 33223 ssh2', nowMs);
    assert.ok(okKey);
    assert.equal(okKey.severity, 'info');
  });

  it('parses Nginx/Apache CLF access logs, detects probes, and redacts query secrets', () => {
    const redacted = redactQuerySecrets('/api/login?token=abc123&password=xyz&ok=1');
    assert.equal(redacted, '/api/login?token=***&password=***&ok=1');

    const probe = parseWebAccessLine('198.51.100.77 - - [02/Jan/2027:14:30:00 +0000] "GET /.env?secret=topsecret HTTP/1.1" 404 162 "-" "curl/8.0"', nowMs);
    assert.ok(probe);
    assert.equal(probe.action, 'web_probe');
    assert.ok(probe.path?.includes('secret=***'));
    assert.ok(!probe.rawLine.includes('topsecret'));

    const err = parseWebErrorLine('2027/01/02 14:35:00 [error] 12#12: *9 upstream timed out while reading response header, client: 203.0.113.9, request: "GET /checkout?token=secret9 HTTP/1.1"', nowMs);
    assert.ok(err);
    assert.equal(err.ip, '203.0.113.9');
    assert.ok(!err.rawLine.includes('secret9'));
  });

  it('parses fail2ban, ufw block, and kernel OOM events', () => {
    const f2b = parseFail2banLogLine('2027-01-02 14:40:00,123 fail2ban.actions [555]: NOTICE [sshd] Ban 203.0.113.5', nowMs);
    assert.ok(f2b);
    assert.equal(f2b.action, 'f2b_ban');
    assert.equal(f2b.jail, 'sshd');

    const ufw = parseKernelEventLine('2027-01-02T14:45:00Z srv kernel: [UFW BLOCK] IN=eth0 SRC=203.0.113.55 DST=10.0.0.1 DPT=22', nowMs);
    assert.ok(ufw);
    assert.equal(ufw.action, 'ufw_block');

    const oom = parseKernelEventLine('2027-01-02T14:46:00Z srv kernel: Out of memory: Killed process 999 (node)', nowMs);
    assert.ok(oom);
    assert.equal(oom.action, 'oom_kill');
    assert.equal(oom.severity, 'critical');
  });

  it('matches IPv4/IPv6 CIDR and enforces anti-lockout guards', () => {
    assert.equal(isIpInCidr('10.7.0.25', '10.7.0.0/24'), true);
    assert.equal(isIpInCidr('10.8.0.25', '10.7.0.0/24'), false);
    assert.equal(isIpInCidr('2001:db8::5', '2001:db8::/32'), true);
    assert.equal(isIpInCidr('2001:db9::5', '2001:db8::/32'), false);
    assert.equal(isProtectedFromBlock('127.0.0.1', '203.0.113.1').protected, true);
    assert.equal(isProtectedFromBlock('203.0.113.1', '203.0.113.1').protected, true);
    assert.equal(isProtectedFromBlock('203.0.113.9', '203.0.113.1', true).protected, true);
    assert.equal(isProtectedFromBlock('203.0.113.9', '203.0.113.1', false).protected, false);
  });

  it('correlates Fail2ban/UFW status, neutralizes CSV formulas, and validates quick actions', () => {
    const nonce = 'testnonce1';
    const raw = [
      `---NONCE:${nonce}---`,
      `---CLIENT_IP_${nonce}---`,
      '198.51.100.1',
      `__END_${nonce}__`,
      `---AUTH_${nonce}---`,
      ...Array.from({ length: 6 }, () => '2027-01-02T14:00:00Z srv sshd[1]: Failed password for invalid user admin from 203.0.113.5 port 2222 ssh2'),
      '2027-01-02T14:05:00Z srv sshd[1]: Accepted publickey for root from 198.51.100.1 port 5555 ssh2',
      '2027-01-02T14:01:00Z srv sshd[1]: Failed password for root from 10.7.0.99 port 2223 ssh2',
      `__END_${nonce}__`,
      `---NGINX_ACCESS_${nonce}---`,
      '203.0.113.5 - - [02/Jan/2027:14:10:00 +0000] "GET /.env HTTP/1.1" 404 100 "-" "curl"',
      `__END_${nonce}__`,
      `---FAIL2BAN_STATUS_${nonce}---`,
      '__F2B_INSTALLED__',
      '__JAIL:sshd__',
      '   |- Banned IP list: 203.0.113.5',
      '__IGNORE:10.7.0.0/24 127.0.0.1/8',
      `__END_${nonce}__`,
      `---UFW_STATUS_${nonce}---`,
      'Status: active',
      '[ 1] Anywhere DENY IN 203.0.113.88',
      `__END_${nonce}__`,
      `---KERNEL_${nonce}---`,
      '2027-01-02T14:20:00Z srv kernel: Out of memory: Killed process 42 (php)',
      `__END_${nonce}__`,
    ].join('\n');

    const analysis = analyzeSecurityLogs(raw, { timeWindow: '24h', nowMs });
    assert.equal(analysis.fail2banInstalled, true);
    assert.equal(analysis.ufwActive, true);
    assert.equal(analysis.summary.oomCount, 1);
    const attacker = analysis.topAttackers.find((a) => a.ip === '203.0.113.5');
    assert.ok(attacker);
    assert.deepEqual(attacker.f2bBannedJails, ['sshd']);
    assert.equal(attacker.webProbes, 1);
    const wl = analysis.topAttackers.find((a) => a.ip === '10.7.0.99');
    assert.ok(wl);
    assert.equal(wl.f2bWhitelisted, true);

    const csv = exportSecurityReportCsv(analysis);
    assert.ok(csv.includes('"203.0.113.5"'));

    const aiPrompt = buildAiSecurityAnalysisPrompt(analysis, 'prod-1');
    assert.ok(aiPrompt.includes('203.0.113.5'));
    assert.match(buildQuickBanFail2banCommand('sshd', '203.0.113.9', true), /sudo -n fail2ban-client set 'sshd' banip '203\.0\.113\.9'/);
    assert.match(buildQuickUfwDenyCommand('203.0.113.9', true), /sudo -n ufw insert 1 deny from '203\.0\.113\.9' to any/);
    assert.throws(() => buildQuickBanFail2banCommand('bad;rm', '203.0.113.9'));
    assert.throws(() => buildQuickUfwDenyCommand('not-an-ip'));
  });

  it('normalizes IPv4-mapped IPv6 addresses in SSH and web logs', () => {
    const f = parseSshAuthLine('2027-01-02T14:10:00+00:00 srv sshd[123]: Failed password for root from ::ffff:203.0.113.55 port 51234 ssh2', nowMs);
    assert.ok(f);
    assert.equal(f.ip, '203.0.113.55');

    const w = parseWebAccessLine('::ffff:198.51.100.22 - - [02/Jan/2027:14:30:00 +0000] "GET /.env HTTP/1.1" 404 162 "-" "curl/8.0"', nowMs);
    assert.ok(w);
    assert.equal(w.ip, '198.51.100.22');
  });

  it('generates syntactically valid collector script (bash -n)', () => {
    const script = buildSecurityLogCollectCommand({ timeWindow: '24h', maxLines: 1000, useSudo: true, nonce: 'n123' });
    assert.ok(script.includes('sudo -n '));
    execFileSync('bash', ['-n'], { input: script });
  });
});
