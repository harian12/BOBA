import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import {
  parseEnvFile,
  computeEnvDiff,
  lintEnvFile,
  isSensitiveEnvKey,
  maskEnvValue,
  buildWriteEnvAtomicCommand,
  buildReadEnvPairCommand,
  buildDetectEnvFilesCommand,
  parseReadEnvPairOutput,
  buildSafeAiEnvLintPrompt,
  isWebrootExposedEnvPath,
} from '../app/utils/envConfigDiff.ts';

describe('envConfigDiff parser, linter, diff, and atomic commands', () => {
  it('parses quotes, escaped quotes, multiline values, export prefix, inline comments, and CRLF', () => {
    const content = [
      '# comment',
      'export APP_ENV=production',
      'DB_HOST = 127.0.0.1 # inline comment',
      'GREETING="hello \\"world\\""',
      'PRIVATE_KEY="LINE1',
      'LINE2"',
      "SINGLE='keep # hash'",
      'INVALID_LINE_NO_EQ',
    ].join('\r\n');

    const { entries, invalidLines } = parseEnvFile(content);
    assert.equal(invalidLines.length, 1);
    const byKey = new Map(entries.map((e) => [e.key, e]));
    assert.equal(byKey.get('APP_ENV')?.hasExportPrefix, true);
    assert.equal(byKey.get('DB_HOST')?.value, '127.0.0.1');
    assert.equal(byKey.get('GREETING')?.value, 'hello "world"');
    assert.equal(byKey.get('PRIVATE_KEY')?.value, 'LINE1\nLINE2');
    assert.equal(byKey.get('SINGLE')?.value, 'keep # hash');
  });

  it('computes diffs and detects sensitive keys & lint issues', () => {
    const left = 'APP_ENV=production\nAPP_DEBUG=true\nAPP_DEBUG=false\nDB_PASS=\nNOTES=hello world\nOLD=1';
    const right = 'APP_ENV=production\nDB_PASS=secret\nNEW_KEY=2\nOLD=1';

    const diff = computeEnvDiff(left, right);
    assert.equal(diff.find((d) => d.key === 'NEW_KEY')?.kind, 'added');
    assert.equal(diff.find((d) => d.key === 'NOTES')?.kind, 'removed');
    assert.equal(diff.find((d) => d.key === 'DB_PASS')?.kind, 'changed');
    assert.equal(diff.find((d) => d.key === 'OLD')?.kind, 'unchanged');

    assert.equal(isSensitiveEnvKey('APP_ENV'), false);
    assert.equal(isSensitiveEnvKey('DB_PASSWORD'), true);
    assert.equal(maskEnvValue('secret'), '••••••••');

    const issues = lintEnvFile(left, {
      environment: 'production',
      exampleContent: 'APP_ENV=production\nREQUIRED_API_KEY=\n',
      remotePath: '/var/www/public/.env',
    });
    const codes = new Set(issues.map((i) => i.code));
    assert.ok(codes.has('WEBROOT_EXPOSURE'));
    assert.ok(codes.has('DUPLICATE_KEY'));
    assert.ok(codes.has('PROD_DEBUG_ENABLED'));
    assert.ok(codes.has('EMPTY_VALUE'));
    assert.ok(codes.has('UNQUOTED_SPACE'));
    assert.ok(codes.has('MISSING_FROM_EXAMPLE'));

    assert.equal(isWebrootExposedEnvPath('/var/www/app/.env'), false);
    const aiPrompt = buildSafeAiEnvLintPrompt('/var/www/app/.env', issues);
    assert.ok(!aiPrompt.includes('secret'));
  });

  it('generates valid read/write atomic shell commands preserving permissions', () => {
    const readCmd = buildReadEnvPairCommand('/var/www/app/.env', { useSudo: true, nonce: 'ev1' });
    execFileSync('bash', ['-n'], { input: readCmd });
    assert.ok(readCmd.includes('command -v base64'));
    assert.ok(readCmd.includes('ENV_IS_DIR=1'));
    assert.ok(readCmd.includes('.env.example'));

    const detectCmd = buildDetectEnvFilesCommand(['/custom/projects'], true);
    execFileSync('bash', ['-n'], { input: detectCmd });
    assert.ok(detectCmd.includes("'/custom/projects'"));
    assert.ok(detectCmd.includes("'/home'"));
    assert.ok(detectCmd.includes("'/root'"));
    assert.ok(detectCmd.includes("'/app'"));
    assert.ok(detectCmd.includes('*.boba.bak*'));

    const dirParsed = parseReadEnvPairOutput('---NONCE:ev1---\nENV_IS_DIR=1\n');
    assert.equal(dirParsed.isDir, true);
    assert.equal(dirParsed.exists, false);

    const envB64 = Buffer.from('APP_ENV=production\nSECRET=abc\n', 'utf8').toString('base64');
    const parsed = parseReadEnvPairOutput(
      `---NONCE:ev1---\nENV_EXISTS=1\nENV_SIZE=29\nENV_MODE=640\nENV_TRUNC=0\n---ENV_B64_ev1---\n${envB64}\n---ENV_END_ev1---\n`,
    );
    assert.equal(parsed.isDir, false);
    assert.equal(parsed.exists, true);
    assert.equal(parsed.mode, '640');
    assert.ok(parsed.content.includes('APP_ENV=production'));

    const writeCmd = buildWriteEnvAtomicCommand('/var/www/app/.env', 'APP_ENV=production\nDB_PASS=xyz\n', {
      useSudo: true,
      createBackup: true,
      restartHint: 'pm2:api',
    });
    execFileSync('bash', ['-n'], { input: writeCmd });
    assert.ok(writeCmd.includes('umask 077'));
    assert.ok(writeCmd.includes('chmod 600 "$_bak"'));
    assert.ok(!writeCmd.includes('DB_PASS=xyz'), 'Payload must be base64-staged');
    assert.ok(writeCmd.includes('pm2 reload'));
  });
});
