import test from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import {
  isValidComposeProjectName,
  isValidRemoteAbsPath,
} from '../app/utils/shellSafe.ts';
import {
  COMPOSE_MARKER_DISK,
  COMPOSE_MARKER_ENV,
  COMPOSE_MARKER_ENV_EXISTS,
  COMPOSE_MARKER_IMG_CHECK,
  COMPOSE_MARKER_LABELS,
  COMPOSE_MARKER_LS,
  COMPOSE_MARKER_META,
  COMPOSE_MARKER_SERVICES_JSON,
  COMPOSE_MARKER_SERVICES_TSV,
  COMPOSE_MARKER_YAML,
  COMPOSE_PRESETS,
  appendCappedOutput,
  buildComposeActionCommand,
  buildComposeLogCommand,
  buildComposeServicesCommand,
  buildDetectAndListStacksCommand,
  buildImageUpdateCheckCommand,
  buildInstallComposeCommand,
  buildReadComposeFilesCommand,
  buildReadComposeFilesRequest,
  buildSaveComposeFilesCommand,
  buildSaveComposeFilesCommands,
  buildValidateComposeYamlCommand,
  buildComposeActionStream,
  countEnvSecretKeys,
  getComposeStackKey,
  isLocalOnlyImageRef,
  isValidComposeFilePath,
  isValidComposeServiceName,
  maskEnvSecrets,
  normalizeProjectName,
  parseComposeServices,
  parseComposeStacks,
  parseCustomPaths,
  parseImageUpdateResult,
  parseReadComposeFiles,
  stripAnsi,
  type DockerComposeStack,
} from '../app/utils/dockerCompose.ts';
import { sanitizeLogsForAi } from '../app/utils/logSanitizer.ts';

function findBash(): string | null {
  const candidates = [
    'C:\\Program Files\\Git\\bin\\bash.exe',
    'C:\\Program Files\\Git\\usr\\bin\\bash.exe',
    '/bin/bash',
    '/usr/bin/bash',
  ];
  for (const c of candidates) {
    if (existsSync(c)) return c;
  }
  return null;
}

const sampleStack: DockerComposeStack = {
  name: 'webapp',
  status: 'running(2)',
  runningCount: 2,
  totalCount: 2,
  configFiles: ['/opt/webapp/compose.yaml', '/opt/webapp/compose.prod.yaml'],
  workingDir: '/opt/webapp',
  source: 'both',
};

test('compose validators: project name, file path, service name, and local-only refs', () => {
  assert.equal(isValidComposeProjectName('webapp'), true);
  assert.equal(isValidComposeProjectName('my_app-01'), true);
  assert.equal(isValidComposeProjectName('MyApp'), false);
  assert.equal(isValidComposeProjectName('-bad'), false);
  assert.equal(isValidComposeProjectName('bad;name'), false);
  assert.equal(isValidComposeProjectName(''), false);

  assert.equal(isValidRemoteAbsPath('/opt/app'), true);
  assert.equal(isValidRemoteAbsPath('/opt/../etc/passwd'), false);
  assert.equal(isValidRemoteAbsPath('relative/path'), false);

  assert.equal(isValidComposeFilePath('/opt/app/compose.yaml'), true);
  assert.equal(isValidComposeFilePath('/opt/app/docker-compose.yml'), true);
  assert.equal(isValidComposeFilePath('/opt/app/compose.txt'), false);
  assert.equal(isValidComposeFilePath('/opt/app/../compose.yaml'), false);
  assert.equal(isValidComposeFilePath('/opt/app/'), false);

  assert.equal(isValidComposeServiceName('web'), true);
  assert.equal(isValidComposeServiceName('api-v2_prod.1'), true);
  assert.equal(isValidComposeServiceName('-rf'), false);
  assert.equal(isValidComposeServiceName('web;id'), false);

  assert.equal(isLocalOnlyImageRef('localhost/my-app:latest'), true);
  assert.equal(isLocalOnlyImageRef('<none>:<none>'), true);
  assert.equal(isLocalOnlyImageRef('sha256:abc123'), true);
  assert.equal(isLocalOnlyImageRef('nginx:alpine'), false);

  assert.equal(normalizeProjectName('My App 2027!'), 'my-app-2027-');
  assert.deepEqual(parseCustomPaths('["/opt/custom", "relative", "/bad/../path", "/srv/s1"]'), [
    '/opt/custom',
    '/srv/s1',
  ]);
  assert.deepEqual(parseCustomPaths('{invalid'), []);
});

test('maskEnvSecrets and ANSI/output utilities', () => {
  const env = [
    '# Database config',
    'POSTGRES_DB=appdb',
    'POSTGRES_USER=appuser',
    'POSTGRES_PASSWORD=super-secret-value',
    'export API_TOKEN=tok_123456',
    'EMPTY_SECRET=',
    'PORT=3000',
  ].join('\n');

  const masked = maskEnvSecrets(env);
  assert.ok(masked.includes('POSTGRES_DB=appdb'));
  assert.ok(masked.includes('POSTGRES_PASSWORD=********'));
  assert.ok(masked.includes('export API_TOKEN=********'));
  assert.ok(masked.includes('EMPTY_SECRET='));
  assert.ok(masked.includes('PORT=3000'));
  assert.equal(masked.includes('super-secret-value'), false);
  assert.equal(masked.includes('tok_123456'), false);
  assert.equal(countEnvSecretKeys(env), 2);

  const colored = '\x1b[32mOK\x1b[0m\r\nNext line\r';
  assert.equal(stripAnsi(colored), 'OK\nNext line\n');
  assert.equal(appendCappedOutput('abcde', 'fgh', 5), 'defgh');
});

test('parseComposeStacks handles compose v2 JSON array, JSONL, v1 labels, and disk deduplication', () => {
  const rawArray = [
    COMPOSE_MARKER_META,
    'docker_bin=/usr/bin/docker',
    'mode=plugin_v2',
    'version=2.29.1',
    'pkg_mgr=apt',
    COMPOSE_MARKER_LS,
    JSON.stringify([
      {
        Name: 'webapp',
        Status: 'running(2), exited(1)',
        ConfigFiles: '/opt/webapp/compose.yaml,/opt/webapp/compose.prod.yaml',
      },
    ]),
    COMPOSE_MARKER_LABELS,
    'abc123\trunning\tlegacy\t/srv/legacy\t/srv/legacy/docker-compose.yml',
    'def456\texited\tlegacy\t/srv/legacy\t/srv/legacy/docker-compose.yml',
    COMPOSE_MARKER_DISK,
    '/opt/webapp/compose.yaml',
    '/opt/stopped-app/docker-compose.yaml',
    '/opt/stopped-app/compose.yaml',
  ].join('\n');

  const parsed = parseComposeStacks(rawArray);
  assert.equal(parsed.dockerBin, '/usr/bin/docker');
  assert.equal(parsed.composeMode, 'plugin_v2');
  assert.equal(parsed.composeVersion, '2.29.1');
  assert.equal(parsed.pkgManager, 'apt');
  assert.equal(parsed.stacks.length, 3);

  const webapp = parsed.stacks.find((s) => s.name === 'webapp');
  assert.ok(webapp);
  assert.equal(webapp.runningCount, 2);
  assert.equal(webapp.totalCount, 3);
  assert.equal(webapp.source, 'both');
  assert.deepEqual(webapp.configFiles, ['/opt/webapp/compose.yaml', '/opt/webapp/compose.prod.yaml']);

  const legacy = parsed.stacks.find((s) => s.name === 'legacy');
  assert.ok(legacy);
  assert.equal(legacy.runningCount, 1);
  assert.equal(legacy.totalCount, 2);
  assert.equal(legacy.source, 'runtime');

  const stopped = parsed.stacks.find((s) => s.name === 'stopped-app');
  assert.ok(stopped);
  assert.equal(stopped.status, 'not_started');
  assert.equal(stopped.source, 'disk');
  // Prefers compose.yaml over docker-compose.yaml
  assert.deepEqual(stopped.configFiles, ['/opt/stopped-app/compose.yaml']);

  // Also test JSONL format from newer Docker Compose versions
  const rawJsonl = [
    COMPOSE_MARKER_META,
    'mode=standalone_v1',
    'version=1.29.2',
    COMPOSE_MARKER_LS,
    '{"Name":"alpha","Status":"running(1)","ConfigFiles":"/opt/alpha/compose.yml"}',
    '{"Name":"beta","Status":"exited(2)","ConfigFiles":"/opt/beta/compose.yml"}',
    COMPOSE_MARKER_LABELS,
    COMPOSE_MARKER_DISK,
  ].join('\n');
  const parsedJsonl = parseComposeStacks(rawJsonl);
  assert.equal(parsedJsonl.composeMode, 'standalone_v1');
  assert.equal(parsedJsonl.stacks.length, 2);
  assert.equal(parsedJsonl.stacks[0]?.name, 'alpha');
  assert.equal(parsedJsonl.stacks[1]?.name, 'beta');
});

test('parseComposeServices handles JSON publishers and TSV fallback', () => {
  const rawJson = [
    COMPOSE_MARKER_SERVICES_JSON,
    JSON.stringify([
      {
        Service: 'web',
        Name: 'webapp-web-1',
        Image: 'nginx:alpine',
        State: 'running',
        Status: 'Up 2 hours (healthy)',
        Health: 'healthy',
        Publishers: [{ URL: '127.0.0.1', PublishedPort: 8080, TargetPort: 80, Protocol: 'tcp' }],
      },
    ]),
    COMPOSE_MARKER_SERVICES_TSV,
  ].join('\n');

  const services = parseComposeServices(rawJson);
  assert.equal(services.length, 1);
  assert.equal(services[0]?.service, 'web');
  assert.equal(services[0]?.health, 'healthy');
  assert.equal(services[0]?.ports, '127.0.0.1:8080->80/tcp');

  const rawTsv = [
    COMPOSE_MARKER_SERVICES_JSON,
    COMPOSE_MARKER_SERVICES_TSV,
    'db\twebapp-db-1\tpostgres:16\trunning\tUp 5 days\t127.0.0.1:5432->5432/tcp',
  ].join('\n');

  const tsvServices = parseComposeServices(rawTsv);
  assert.equal(tsvServices.length, 1);
  assert.equal(tsvServices[0]?.service, 'db');
  assert.equal(tsvServices[0]?.containerName, 'webapp-db-1');
  assert.equal(tsvServices[0]?.image, 'postgres:16');
});

test('parseReadComposeFiles and parseImageUpdateResult', () => {
  const rawFiles = [
    COMPOSE_MARKER_YAML,
    'services:\n  web:\n    image: nginx:alpine',
    COMPOSE_MARKER_ENV_EXISTS,
    '1',
    COMPOSE_MARKER_ENV,
    'FOO=bar',
  ].join('\n');
  const read = parseReadComposeFiles(rawFiles);
  assert.equal(read.envExists, true);
  assert.equal(read.env, 'FOO=bar');
  assert.ok(read.yaml.includes('nginx:alpine'));

  const d1 = `sha256:${'a'.repeat(64)}`;
  const d2 = `sha256:${'b'.repeat(64)}`;

  const upToDate = parseImageUpdateResult(
    'nginx:alpine',
    `${COMPOSE_MARKER_IMG_CHECK}\nLOCAL=${d2},${d1},\nREMOTE=${d1}\nSTATUS=ok\n`,
  );
  assert.equal(upToDate.status, 'up_to_date');

  const outdated = parseImageUpdateResult(
    'nginx:alpine',
    `${COMPOSE_MARKER_IMG_CHECK}\nLOCAL=${d1},\nREMOTE=${d2}\nSTATUS=ok\n`,
  );
  assert.equal(outdated.status, 'update_available');

  const localOnly = parseImageUpdateResult(
    'my-local:latest',
    `${COMPOSE_MARKER_IMG_CHECK}\nSTATUS=local_only\n`,
  );
  assert.equal(localOnly.status, 'local_only');

  const errRes = parseImageUpdateResult(
    'private.reg/app:1',
    `${COMPOSE_MARKER_IMG_CHECK}\nLOCAL=${d1},\nSTATUS=error\nERR=unauthorized\n`,
  );
  assert.equal(errRes.status, 'error');
  assert.equal(errRes.error, 'unauthorized');
});

test('command builders enforce path/ref validation and generate valid POSIX scripts', () => {
  assert.throws(() =>
    buildReadComposeFilesCommand('/opt/../etc/passwd.yaml', false),
  );
  assert.throws(() =>
    buildReadComposeFilesCommand('/opt/app/not-yaml.txt', false),
  );
  assert.throws(() =>
    buildComposeLogCommand({
      mode: 'plugin_v2',
      stack: sampleStack,
      service: 'web;id',
      tailLines: 100,
      follow: false,
      useSudo: false,
    }),
  );
  assert.throws(() =>
    buildImageUpdateCheckCommand('nginx;whoami', false),
  );

  const scripts = [
    buildDetectAndListStacksCommand({ useSudo: false, scanDisk: true, customPaths: ['/data/apps'] }),
    buildDetectAndListStacksCommand({ useSudo: true, scanDisk: false }),
    buildComposeServicesCommand('plugin_v2', sampleStack, false),
    buildComposeServicesCommand('standalone_v1', sampleStack, true),
    buildComposeActionCommand('plugin_v2', sampleStack, 'up', { useSudo: false }),
    buildComposeActionCommand('plugin_v2', sampleStack, 'up_build', { useSudo: true, forLiveStream: true }),
    buildComposeActionCommand('standalone_v1', sampleStack, 'down_volumes', { useSudo: true }),
    buildComposeActionCommand('plugin_v2', sampleStack, 'pull', { useSudo: false, forLiveStream: true }),
    buildComposeActionCommand('plugin_v2', sampleStack, 'config_test', { useSudo: false }),
    buildComposeLogCommand({
      mode: 'plugin_v2',
      stack: sampleStack,
      service: 'web',
      tailLines: 200,
      follow: true,
      useSudo: true,
      forLiveStream: true,
    }),
    buildReadComposeFilesCommand('/opt/webapp/compose.yaml', true),
    buildValidateComposeYamlCommand({
      composePath: '/opt/webapp/compose.yaml',
      yamlContent: COMPOSE_PRESETS[0]!.yamlTemplate,
      envContent: 'A=1\n',
      saveEnv: true,
      projectName: 'webapp',
      useSudo: true,
    }),
    buildSaveComposeFilesCommand({
      composePath: '/opt/webapp/compose.yaml',
      yamlContent: COMPOSE_PRESETS[1]!.yamlTemplate,
      envContent: COMPOSE_PRESETS[1]!.envTemplate,
      saveEnv: true,
      projectName: 'postgres-db',
      useSudo: false,
      upAfterSave: true,
    }),
    buildImageUpdateCheckCommand('nginx:alpine', true),
    buildInstallComposeCommand(true),
  ];

  // Ensure atomic mktemp + backup + config -q + chmod 600 + base64 error check appear in save command
  const saveCmd = scripts[12]!;
  assert.ok(saveCmd.includes('mktemp'));
  assert.ok(saveCmd.includes('umask 077'));
  assert.ok(saveCmd.includes('base64 -d "$1" > "$2"'));
  assert.ok(saveCmd.includes('.boba.bak'));
  assert.ok(saveCmd.includes('config -q'));
  assert.ok(saveCmd.includes('chmod 600'));
  assert.ok(saveCmd.includes('up -d --remove-orphans'));

  // Ensure bash -n passes on every generated script
  const bash = findBash();
  if (bash) {
    for (let i = 0; i < scripts.length; i++) {
      execFileSync(bash, ['-n'], { input: scripts[i]!, encoding: 'utf8' });
    }
  }
});

test('audit regression tests: same-dir stacks, relative configFiles, nonce read, multiline env, sanitizeLogsForAi, multi-arch manifest, chunked save', () => {
  // 1. Strict validators reject trailing newlines and // or /./
  assert.equal(isValidComposeProjectName('webapp\n'), false);
  assert.equal(isValidRemoteAbsPath('/opt//app/compose.yaml'), false);
  assert.equal(isValidRemoteAbsPath('/opt/./app/compose.yaml'), false);

  // 2. Same workingDir with 2 distinct Compose projects must NOT collide
  const sameDirRaw = [
    COMPOSE_MARKER_META,
    'mode=plugin_v2',
    'sudo_required=1',
    'permission_denied=0',
    COMPOSE_MARKER_LS,
    JSON.stringify([
      { Name: 'infra-db', Status: 'running(1)', ConfigFiles: '/opt/infra/compose.db.yml' },
      { Name: 'infra-app', Status: 'running(2)', ConfigFiles: '/opt/infra/compose.app.yml' },
    ]),
    COMPOSE_MARKER_LABELS,
    'aaa1\trunning\tlegacy-rel\t/srv/rel\tdocker-compose.yml',
    COMPOSE_MARKER_DISK,
    '/opt/infra/compose.db.yml',
  ].join('\n');
  const parsed = parseComposeStacks(sameDirRaw);
  assert.equal(parsed.sudoRequired, true);
  assert.equal(parsed.stacks.length, 3);
  const db = parsed.stacks.find((s) => s.name === 'infra-db')!;
  const app = parsed.stacks.find((s) => s.name === 'infra-app')!;
  const rel = parsed.stacks.find((s) => s.name === 'legacy-rel')!;
  assert.notEqual(getComposeStackKey(db), getComposeStackKey(app));
  assert.deepEqual(rel.configFiles, ['/srv/rel/docker-compose.yml']);

  // 3. Nonce-delimited base64 read preserves leading/trailing whitespace & prevents marker collision
  const trickyYaml = `  services:\n    web:\n      environment:\n        NOTE: "${COMPOSE_MARKER_ENV}"\n\n`;
  const readReq = buildReadComposeFilesRequest('/opt/app/compose.yaml', true);
  const yamlB64 = Buffer.from(trickyYaml, 'utf8').toString('base64');
  const envB64 = Buffer.from('DB_PASS=abc\n', 'utf8').toString('base64');
  const readResp = [
    `__META_${readReq.nonce}__`,
    'env_exists=1',
    `yaml_bytes=${Buffer.byteLength(trickyYaml)}`,
    'env_bytes=999999',
    `__YAML_${readReq.nonce}__`,
    yamlB64,
    `__ENDYAML_${readReq.nonce}__`,
    `__ENV_${readReq.nonce}__`,
    envB64,
    `__ENDENV_${readReq.nonce}__`,
  ].join('\n');
  const readParsed = parseReadComposeFiles(readResp, readReq.nonce);
  assert.equal(readParsed.yaml, trickyYaml);
  assert.equal(readParsed.env, 'DB_PASS=abc\n');
  assert.equal(readParsed.yamlTruncated, false);
  assert.equal(readParsed.envTruncated, true);

  // 4. Multiline .env secret masking + expanded keys + sanitizeLogsForAi
  const envMulti = [
    'DB_PASS=secret1',
    'APP_KEY=base64:xyz',
    'DATABASE_URL=postgres://admin:pw123@db:5432/app',
    'PRIVATE_KEY="-----BEGIN PRIVATE KEY-----',
    'LINE_TWO_SECRET_DATA',
    '-----END PRIVATE KEY-----"',
    'PORT=3000',
  ].join('\n');
  const maskedEnv = maskEnvSecrets(envMulti);
  assert.equal(maskedEnv.includes('secret1'), false);
  assert.equal(maskedEnv.includes('base64:xyz'), false);
  assert.equal(maskedEnv.includes('pw123'), false);
  assert.equal(maskedEnv.includes('LINE_TWO_SECRET_DATA'), false);
  assert.ok(maskedEnv.includes('PORT=3000'));
  assert.equal(countEnvSecretKeys(envMulti), 4);

  const dirtyLog =
    'web-1 | foo=bar DB_PASSWORD=mysecret\n{"password":"jsonsecret"}\nAuthorization: Basic dXNlcjpwYXNz\nGET /cb?access_token=tok999 HTTP/1.1\nredis-cli -a redispass ping\neyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjMifQ.c2lnbmF0dXJlMTIz\n';
  const cleanLog = sanitizeLogsForAi(dirtyLog);
  for (const leak of ['mysecret', 'jsonsecret', 'dXNlcjpwYXNz', 'tok999', 'redispass', 'eyJhbGci']) {
    assert.equal(cleanLog.includes(leak), false, `Secret leaked: ${leak}`);
  }

  // 5. Multi-arch manifest inspect --verbose selects host arch digest
  const dAmd = `sha256:${'1'.repeat(64)}`;
  const dArm = `sha256:${'2'.repeat(64)}`;
  const manifestRaw = [
    COMPOSE_MARKER_IMG_CHECK,
    `LOCAL=${dArm},`,
    'ARCH=arm64',
    'MANIFEST_JSON_START',
    JSON.stringify([
      { Descriptor: { digest: dAmd, platform: { os: 'linux', architecture: 'amd64' } } },
      { Descriptor: { digest: dArm, platform: { os: 'linux', architecture: 'arm64' } } },
    ]),
    'MANIFEST_JSON_END',
    'STATUS=manifest',
  ].join('\n');
  assert.equal(parseImageUpdateResult('nginx:alpine', manifestRaw).status, 'up_to_date');

  // 6. Nonce sudo stream wrapper & chunked large YAML save stay under MAX_ARG_STRLEN
  const streamSpec = buildComposeActionStream(sampleStack, 'up', true);
  assert.ok(streamSpec.command.includes(streamSpec.sudoPromptTag));
  assert.ok(streamSpec.command.includes(streamSpec.authOkMarker));
  assert.ok(streamSpec.command.includes(streamSpec.exitPrefix));

  const largeYaml = `services:\n  web:\n    image: nginx:alpine\n${'    # padding comment line here\n'.repeat(3500)}`;
  const saveCmds = buildSaveComposeFilesCommands({
    composePath: '/opt/webapp/compose.yaml',
    yamlContent: largeYaml,
    saveEnv: false,
    projectName: 'webapp',
    useSudo: true,
  });
  assert.ok(saveCmds.length >= 3);
  for (const cmd of saveCmds) {
    assert.ok(cmd.length < 70_000);
  }
  assert.ok(saveCmds[saveCmds.length - 1]!.includes('SAVE_OK'));
});
