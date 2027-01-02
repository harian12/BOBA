import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import {
  validateBackupJob,
  buildBackupEnvCheckCommand,
  buildBackupJobScript,
  buildUpsertBackupJobCommand,
  buildDeleteBackupJobCommand,
  buildListArchivesCommand,
  buildRunBackupJobNowCommand,
  buildSaveStorageTargetCommand,
  buildStorageTestCommand,
  buildVerifyArchiveCommand,
  buildRestoreFilesToStagingCommand,
  parseBackupCenterStatus,
  parseArchiveList,
  type BackupJobConfig,
  type BackupStorageTarget,
} from '../app/utils/backupCenter.ts';

const localTarget: BackupStorageTarget = {
  id: 'local1',
  name: 'Lokal',
  type: 'local',
  localDir: '/var/backups/boba-center',
  hasCredentials: false,
};

const r2Target: BackupStorageTarget = {
  id: 'r2prod',
  name: 'Cloudflare R2',
  type: 's3_rclone',
  endpointUrl: 'https://abc.r2.cloudflarestorage.com',
  region: 'auto',
  bucket: 'my-backups',
  prefix: 'vps/web',
  hasCredentials: true,
};

const baseJob: BackupJobConfig = {
  id: 'web-daily',
  name: 'Web Harian',
  enabled: true,
  schedule: '0 3 * * *',
  sourceType: 'files',
  paths: ['/var/www/app', '/etc/nginx'],
  excludes: ['node_modules', '*.log'],
  storageTargetId: 'local1',
  encrypt: false,
  keepLast: 7,
  keepDays: 30,
  notifyOnSuccess: false,
  notifyOnFailure: true,
  timeoutSeconds: 1800,
  createdAt: '2027-01-02T00:00:00Z',
};

describe('backupCenter validation and script generation', () => {
  it('rejects forbidden paths, bad cron, bad IDs, and unsafe excludes', () => {
    assert.deepEqual(validateBackupJob(baseJob, localTarget), []);
    assert.ok(validateBackupJob({ ...baseJob, id: 'Bad Id!' }, localTarget).length > 0);
    assert.ok(validateBackupJob({ ...baseJob, paths: ['/'] }, localTarget).length > 0);
    assert.ok(validateBackupJob({ ...baseJob, paths: ['/proc'] }, localTarget).length > 0);
    assert.ok(validateBackupJob({ ...baseJob, excludes: ['a;rm -rf /'] }, localTarget).length > 0);
    assert.ok(validateBackupJob({ ...baseJob, schedule: '99 99 * * *' }, localTarget).length > 0);
  });

  it('generates valid POSIX scripts for files, mysql, postgres, and sqlite without secrets in argv', () => {
    const combos: Array<[BackupJobConfig, BackupStorageTarget]> = [
      [baseJob, localTarget],
      [{ ...baseJob, id: 'db-my', sourceType: 'mysql', dbHost: '127.0.0.1', dbPort: 3306, dbUser: 'root', dbName: 'appdb', encrypt: true }, r2Target],
      [{ ...baseJob, id: 'db-pg', sourceType: 'postgres', dbHost: '127.0.0.1', dbPort: 5432, dbUser: 'postgres', dbName: 'appdb' }, { ...r2Target, id: 'aws1', type: 's3_awscli' }],
      [{ ...baseJob, id: 'db-sq', sourceType: 'sqlite', sqlitePath: '/var/www/app/database.sqlite' }, localTarget],
    ];

    for (const [job, target] of combos) {
      const script = buildBackupJobScript(job, target, { isRoot: true });
      execFileSync('bash', ['-n'], { input: script });
      assert.ok(script.includes('umask 077'));
      assert.ok(script.includes('flock -n'));
      // Retention must come AFTER upload / final move
      const retIdx = script.indexOf('Retensi hanya berjalan');
      const mvIdx = script.indexOf('mv -f "$WORK_FILE" "$FINAL_FILE"');
      assert.ok(mvIdx > 0 && retIdx > mvIdx);
      assert.ok(!script.includes('-p"'), 'Never embed MySQL password on CLI');
      assert.ok(!script.includes('PGPASSWORD='), 'Use PGPASSFILE 0600 instead of env var');
    }

    const upsert = buildUpsertBackupJobCommand(
      { ...baseJob, sourceType: 'mysql', dbName: 'appdb', encrypt: true },
      r2Target,
      { dbPassword: 'secret-value-123', encryptionPassphrase: 'enc-value-456' },
      { useSudo: true, isRoot: true },
    );
    execFileSync('bash', ['-n'], { input: upsert });
    assert.ok(!upsert.includes('secret-value-123'), 'Secrets must be base64-staged into 0600 files');
    assert.ok(!upsert.includes('enc-value-456'));

    const saveTarget = buildSaveStorageTargetCommand(r2Target, { accessKeyId: 'AK123', secretAccessKey: 'SK456' }, { useSudo: true, isRoot: true });
    execFileSync('bash', ['-n'], { input: saveTarget });
    assert.ok(!saveTarget.includes('SK456'));
    assert.throws(
      () => buildSaveStorageTargetCommand(r2Target, { accessKeyId: 'AK123\nevil=1', secretAccessKey: 'SK456' }),
      /newline/i,
    );
    assert.throws(
      () => buildSaveStorageTargetCommand({ ...r2Target, bucket: '' }, null),
      /bucket/i,
    );
  });

  it('generates valid env check, verify archive, and staging restore commands', () => {
    const chk = buildBackupEnvCheckCommand(true, true);
    execFileSync('bash', ['-n'], { input: chk });

    const ver = buildVerifyArchiveCommand('/var/backups/boba-center/web-daily/a.tar.gz', { useSudo: true });
    execFileSync('bash', ['-n'], { input: ver });
    assert.ok(ver.includes('BAD_TYPE:'));
    assert.ok(ver.includes('BAD_PATH:'));

    const rest = buildRestoreFilesToStagingCommand('web-daily', '/var/backups/boba-center/web-daily/a.tar.gz.enc', 'a.tar.gz.enc', { useSudo: true, isEncrypted: true });
    execFileSync('bash', ['-n'], { input: rest });
    assert.ok(rest.includes('mktemp -d "/tmp/boba-restore-web-daily-XXXXXX"'));
    assert.ok(rest.includes('RESTORED_TO:$_stage'));

    // Non-root $HOME expansion regression tests
    const nonRootTarget: BackupStorageTarget = { ...localTarget, localDir: undefined };
    const nonRootScript = buildBackupJobScript(baseJob, nonRootTarget, { isRoot: false });
    execFileSync('bash', ['-n'], { input: nonRootScript });
    assert.ok(nonRootScript.includes('DEST_DIR="$HOME/.boba-backup/archives/web-daily"'));
    assert.ok(nonRootScript.includes('-exec rm -f {} +'));

    const runNow = buildRunBackupJobNowCommand('web-daily', { useSudo: false, isRoot: false });
    execFileSync('bash', ['-n'], { input: runNow });
    assert.ok(runNow.includes('"$HOME/.boba-backup/bin/web-daily.sh"'));
    assert.ok(!runNow.includes('/tmp/boba-bk-run.log'));

    const nonRootDel = buildDeleteBackupJobCommand('web-daily', { useSudo: false, isRoot: false, deleteArchives: true });
    execFileSync('bash', ['-n'], { input: nonRootDel });
    assert.ok(nonRootDel.includes('"$HOME/.boba-backup/archives/web-daily"'));

    const nonRootList = buildListArchivesCommand(baseJob, nonRootTarget, { useSudo: false, isRoot: false });
    execFileSync('bash', ['-n'], { input: nonRootList });
    assert.ok(nonRootList.includes('"$HOME/.boba-backup/archives/web-daily"'));

    const nonRootTest = buildStorageTestCommand(nonRootTarget, { useSudo: false, isRoot: false });
    execFileSync('bash', ['-n'], { input: nonRootTest });
    assert.ok(nonRootTest.includes('"$HOME/.boba-backup/archives"'));

    const nonRootVer = buildVerifyArchiveCommand('$HOME/.boba-backup/archives/web-daily/a.tar.gz', {
      isRoot: false,
      jobId: 'web-daily',
      filename: 'a.tar.gz',
    });
    execFileSync('bash', ['-n'], { input: nonRootVer });
    assert.ok(nonRootVer.includes('"$HOME/.boba-backup/archives/web-daily/a.tar.gz"'));
  });

  it('parses status output and archive lists cleanly', () => {
    const raw = [
      '---NONCE:bk1---',
      '---ENV_bk1---',
      'UID=0',
      'HAS_rclone=1',
      'HAS_flock=1',
      'HAS_crontab=1',
      'DISK_AVAIL=12G',
      'DISK_PCT=40%',
      'DISTRO=ubuntu',
      '__END_bk1__',
      '---TARGETS_bk1---',
      '__TARGET_BEGIN__',
      JSON.stringify(localTarget),
      '__TARGET_END__',
      '__END_bk1__',
      '---JOBS_bk1---',
      '__JOB_BEGIN__',
      JSON.stringify(baseJob),
      '__JOB_END__',
      '__END_bk1__',
      '---HISTORY_bk1---',
      JSON.stringify({ jobId: 'web-daily', startedAt: '2027-01-02T03:00:00Z', finishedAt: '2027-01-02T03:00:05Z', durationSec: 5, status: 'success', archiveName: 'web-daily_1.tar.gz', sizeBytes: 1024, message: 'ok' }),
      '__END_bk1__',
    ].join('\n');

    const status = parseBackupCenterStatus(raw);
    assert.equal(status.env.hasRclone, true);
    assert.equal(status.targets.length, 1);
    assert.equal(status.jobs.length, 1);
    assert.equal(status.history[0]!.sizeBytes, 1024);

    const archRaw = [
      '---LOCAL---',
      'total 16',
      '-rw------- 1 root root 2048 2027-01-02 03:00:00.000000000 +0000 web-daily_1.tar.gz',
      '---REMOTE_RCLONE---',
      '[{"Name":"web-daily_1.tar.gz.enc","Size":4096,"ModTime":"2027-01-02T03:00:01Z"}]',
    ].join('\n');
    const archives = parseArchiveList(archRaw);
    assert.equal(archives.length, 2);
    assert.equal(archives[1]!.encrypted, true);
  });
});
