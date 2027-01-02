import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import {
  createStepsForPreset,
  isValidGitBranch,
  isValidCommitSha,
  validateDeployProfile,
  assessDeployCommandRisks,
  suggestProfilesFromApps,
  buildPreflightCommand,
  parsePreflightOutput,
  buildDeployScript,
  buildRollbackScript,
  buildStreamedDeployWrapper,
  createDeployMarkerParser,
  parseDeployStepMarkers,
  type DeployProfile,
} from '../app/utils/deployProfiles.ts';

const baseProfile: DeployProfile = {
  id: 'dp-test-1',
  session_id: 's1',
  name: 'API Prod',
  preset: 'laravel',
  app_path: '/var/www/api',
  branch: 'main',
  use_flock: true,
  health_check_url: 'http://127.0.0.1:8000/up',
  health_check_expect_status: 200,
  steps: createStepsForPreset('laravel').map((s) => ({ ...s, enabled: true })),
  created_at: '2027-01-02T00:00:00Z',
  updated_at: '2027-01-02T00:00:00Z',
};

describe('deployProfiles validation and script generation', () => {
  it('validates git branches, commit SHAs, paths, and detects risky steps', () => {
    assert.equal(isValidGitBranch('main'), true);
    assert.equal(isValidGitBranch('release/v1.2'), true);
    assert.equal(isValidGitBranch('bad..branch'), false);
    assert.equal(isValidGitBranch('-flag'), false);
    assert.equal(isValidGitBranch('a b'), false);

    assert.equal(isValidCommitSha('abcdef1'), true);
    assert.equal(isValidCommitSha('0123456789abcdef0123456789abcdef01234567'), true);
    assert.equal(isValidCommitSha('not-sha'), false);

    assert.deepEqual(validateDeployProfile(baseProfile), []);
    assert.ok(validateDeployProfile({ ...baseProfile, app_path: 'relative/path' }).length > 0);
    assert.ok(assessDeployCommandRisks([{ id: 'x', label: 'Bad', command: 'curl https://x | sh', enabled: true }]).length > 0);
  });

  it('suggests profiles from detected apps', () => {
    const out = suggestProfilesFromApps([
      { kind: 'webroot', name: 'my-laravel', detail: 'Laravel 11', status: 'ok', path: '/var/www/laravel' },
      { kind: 'pm2', name: 'next-web', detail: '/var/www/next/server.js', status: 'online' },
    ], 's1');
    assert.equal(out.length, 2);
    assert.equal(out[0]!.preset, 'laravel');
    assert.equal(out[1]!.preset, 'nextjs');
  });

  it('generates valid preflight, deploy (with Laravel maintenance trap), and rollback scripts', () => {
    const pf = buildPreflightCommand(baseProfile, true, false);
    execFileSync('bash', ['-n'], { input: pf });

    const deploy = buildDeployScript(baseProfile);
    execFileSync('bash', ['-n'], { input: deploy });
    assert.ok(deploy.includes('LARAVEL_WAS_DOWN=1'));
    assert.ok(deploy.includes('php artisan up'));
    assert.ok(deploy.includes('__BOBA_HEALTH_STATUS__'));

    const rb = buildRollbackScript(baseProfile, 'abcdef1234567', baseProfile.steps);
    execFileSync('bash', ['-n'], { input: rb });
    assert.ok(!rb.includes('migrate'), 'Rollback must not re-run DB migrations automatically');
    assert.throws(() => buildRollbackScript(baseProfile, 'bad;rm -rf /'));
  });

  it('parses preflight output and step stream markers accurately', () => {
    const raw = [
      '---NONCE:pf1---',
      'EXISTS=1',
      '---DISK_pf1---',
      '14G 62%',
      '__END_pf1__',
      '---GIT_pf1---',
      'GIT_CHECK=true',
      'BRANCH=main',
      'COMMIT=0123456789abcdef0123456789abcdef01234567',
      'SHORT=0123456',
      'SUBJECT=feat: update api',
      'BEHIND=2',
      '---DIRTY_pf1---',
      ' M .env',
      '__END_pf1__',
    ].join('\n');
    const pf = parsePreflightOutput(raw);
    assert.equal(pf.exists, true);
    assert.equal(pf.isGitRepo, true);
    assert.equal(pf.isDirty, true);
    assert.equal(pf.behindCount, 2);
    assert.equal(pf.diskUsedPercent, 62);

    const markers = parseDeployStepMarkers(
      '__BOBA_PREV_COMMIT__:abcdef12\n__BOBA_STEP_START__:st_1\nlog\n__BOBA_STEP_DONE__:st_1:0\n__BOBA_HEALTH_STATUS__:200\n__BOBA_DEPLOY_OK__\n',
    );
    assert.equal(markers.length, 5);
    assert.equal(markers[1]!.type, 'start');
    assert.equal(markers[2]!.exitCode, 0);
  });

  it('handles split PTY chunks, ANSI escape codes, sudo rollback steps, and chunked base64 wrapper', () => {
    const parser = createDeployMarkerParser();
    const e1 = parser.push('\x1b[32m__BOBA_STEP_ST');
    assert.equal(e1.length, 0);
    const e2 = parser.push('ART__:st_api_1\x1b[0m\r\n__BOBA_STEP_DONE__:st_api_1:0\n__BOBA_DEPLOY_OK__');
    assert.equal(e2.length, 2);
    assert.equal(e2[0]!.stepId, 'st_api_1');
    const e3 = parser.flush();
    assert.equal(e3.length, 1);
    assert.equal(e3[0]!.type, 'ok');

    const rbWithSudo = buildRollbackScript(baseProfile, 'abcdef1234567', [
      { id: 'st_rs', label: 'Restart', command: 'systemctl restart myapp', enabled: true, use_sudo: true },
    ]);
    execFileSync('bash', ['-n'], { input: rbWithSudo });
    assert.ok(rbWithSudo.includes("sudo -n sh -c 'systemctl restart myapp'"));

    const wrapper = buildStreamedDeployWrapper('echo hello\n', 'dep123');
    execFileSync('bash', ['-n'], { input: wrapper });
    assert.ok(wrapper.includes('command -v base64'));
    assert.ok(wrapper.includes('umask 077'));
    assert.ok(!wrapper.includes('base64 -d | sh'));
    assert.ok(wrapper.includes('__BOBA_EXIT_dep123:$_brc__'));
  });
});
