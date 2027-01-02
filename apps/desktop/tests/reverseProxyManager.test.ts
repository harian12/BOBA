import test from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import {
  isValidDomainName,
  isValidNginxSiteName,
  isValidRemoteAbsPath,
} from '../app/utils/shellSafe.ts';
import {
  BOBA_SITE_MARKER,
  CADDYFILE_PATH,
  NGINX_CONF_D,
  NGINX_SITES_AVAILABLE,
  NGINX_SITES_ENABLED,
  PROXY_BACKUP_DIR,
  buildCertbotDeleteCommand,
  buildCertbotIssueCommand,
  buildCertbotRenewCommand,
  buildChunkedSaveRawConfigCommands,
  buildDeleteCaddySiteCommand,
  buildDeleteNginxSiteCommand,
  buildInstallProxyCommand,
  buildProxyCreateBackupCommand,
  buildProxyDeleteBackupCommand,
  buildProxyListBackupsCommand,
  buildProxyLogCommand,
  buildProxyRestoreBackupCommand,
  buildProxyServiceCommand,
  buildProxyStatusCommand,
  buildSaveRawConfigCommand,
  buildToggleNginxSiteCommand,
  buildUpsertCaddySiteCommand,
  buildUpsertNginxSiteCommand,
  generateCaddySiteBlock,
  generateNginxServerBlock,
  isValidEmail,
  isValidMaxBodySize,
  isValidPhpSocket,
  isValidProxyBackupFilename,
  isValidProxyConfigPath,
  makeCaddySiteId,
  parseCaddyBlocks,
  parseCertbotCertificates,
  parseNginxSiteContent,
  parseProxyBackupsList,
  parseProxyStatus,
  parseUpstreamHints,
  removeCaddySiteFromContent,
  upsertCaddySiteInContent,
  validateSiteDraft,
  type ReverseProxySiteDraft,
} from '../app/utils/reverseProxyManager.ts';

function makeDraft(overrides: Partial<ReverseProxySiteDraft> = {}): ReverseProxySiteDraft {
  return {
    engine: 'nginx',
    siteName: 'app.example.com.conf',
    domains: ['app.example.com', 'www.example.com'],
    mode: 'proxy',
    upstreamUrl: 'http://127.0.0.1:3000',
    rootPath: '/var/www/app/public',
    phpSocket: '/run/php/php8.3-fpm.sock',
    redirectTarget: 'https://target.example.com',
    redirectCode: 301,
    websocketSupport: true,
    clientMaxBodySize: '50m',
    forceHttps: false,
    gzipEnabled: true,
    securityHeaders: true,
    extraDirectives: '',
    enableImmediately: true,
    ...overrides,
  };
}

test('shellSafe validators: domain, site name, and absolute remote path', () => {
  assert.equal(isValidDomainName('example.com'), true);
  assert.equal(isValidDomainName('sub-1.app.example.co.id'), true);
  assert.equal(isValidDomainName('*.example.com'), false);
  assert.equal(isValidDomainName('*.example.com', { allowWildcard: true }), true);
  assert.equal(isValidDomainName('*.com', { allowWildcard: true }), false);
  assert.equal(isValidDomainName('localhost'), false);
  assert.equal(isValidDomainName('localhost', { allowLocalhost: true }), true);
  assert.equal(isValidDomainName('bad;domain.com'), false);
  assert.equal(isValidDomainName('-leading.com'), false);
  assert.equal(isValidDomainName('a..b.com'), false);
  assert.equal(isValidDomainName(''), false);

  assert.equal(isValidNginxSiteName('app.example.com.conf'), true);
  assert.equal(isValidNginxSiteName('my_site-01'), true);
  assert.equal(isValidNginxSiteName('../evil.conf'), false);
  assert.equal(isValidNginxSiteName('sub/site.conf'), false);
  assert.equal(isValidNginxSiteName('.hidden'), false);
  assert.equal(isValidNginxSiteName('-flag'), false);

  assert.equal(isValidRemoteAbsPath('/var/www/app/public'), true);
  assert.equal(isValidRemoteAbsPath('/run/php/php8.3-fpm.sock'), true);
  assert.equal(isValidRemoteAbsPath('relative/path'), false);
  assert.equal(isValidRemoteAbsPath('/var/www/../etc/passwd'), false);
  assert.equal(isValidRemoteAbsPath('/var/www;id'), false);
  assert.equal(isValidRemoteAbsPath('/var/www/$(whoami)'), false);
});

test('reverseProxyManager validators reject malicious inputs', () => {
  assert.equal(isValidMaxBodySize(''), true);
  assert.equal(isValidMaxBodySize('50m'), true);
  assert.equal(isValidMaxBodySize('1G'), true);
  assert.equal(isValidMaxBodySize('50m; id'), false);

  assert.equal(isValidEmail('admin@example.com'), true);
  assert.equal(isValidEmail('bad email@example.com'), false);
  assert.equal(isValidEmail('a@b'), false);

  assert.equal(isValidPhpSocket('/run/php/php8.3-fpm.sock'), true);
  assert.equal(isValidPhpSocket('unix:/run/php/php8.2-fpm.sock'), true);
  assert.equal(isValidPhpSocket('127.0.0.1:9000'), true);
  assert.equal(isValidPhpSocket('unix:/run/../etc/passwd'), false);
  assert.equal(isValidPhpSocket('127.0.0.1:99999'), false);

  assert.equal(isValidProxyConfigPath('/etc/nginx/sites-available/app.conf', 'nginx'), true);
  assert.equal(isValidProxyConfigPath('/etc/nginx/../etc/shadow', 'nginx'), false);
  assert.equal(isValidProxyConfigPath('/etc/caddy/Caddyfile', 'nginx'), false);
  assert.equal(isValidProxyConfigPath('/etc/caddy/Caddyfile', 'caddy'), true);
  assert.equal(isValidProxyConfigPath('/etc/passwd'), false);

  assert.equal(isValidProxyBackupFilename('proxy-backup-20270102-150000.tar.gz'), true);
  assert.equal(isValidProxyBackupFilename('../proxy-backup-1.tar.gz'), false);
  assert.equal(isValidProxyBackupFilename('evil.tar.gz'), false);

  assert.ok(validateSiteDraft(makeDraft({ upstreamUrl: 'http://127.0.0.1:3000;id' })).length > 0);
  assert.ok(validateSiteDraft(makeDraft({ domains: ['bad;host.com'] })).length > 0);
  assert.ok(validateSiteDraft(makeDraft({ mode: 'php', phpSocket: 'bad' })).length > 0);
  assert.equal(validateSiteDraft(makeDraft()).length, 0);
});

test('generateNginxServerBlock produces valid configs for all 4 modes', () => {
  const proxyCfg = generateNginxServerBlock(makeDraft());
  assert.ok(proxyCfg.includes(BOBA_SITE_MARKER));
  assert.ok(proxyCfg.includes('server_name app.example.com www.example.com;'));
  assert.ok(proxyCfg.includes('proxy_pass http://127.0.0.1:3000;'));
  assert.ok(proxyCfg.includes('proxy_set_header Upgrade $http_upgrade;'));
  assert.ok(proxyCfg.includes('client_max_body_size 50m;'));
  assert.ok(proxyCfg.includes('gzip on;'));
  assert.ok(proxyCfg.includes('X-Content-Type-Options'));

  const staticCfg = generateNginxServerBlock(makeDraft({ mode: 'static', websocketSupport: false }));
  assert.ok(staticCfg.includes('root /var/www/app/public;'));
  assert.ok(staticCfg.includes('try_files $uri $uri/ =404;'));

  const phpCfg = generateNginxServerBlock(makeDraft({ mode: 'php' }));
  assert.ok(phpCfg.includes('fastcgi_pass unix:/run/php/php8.3-fpm.sock;'));
  assert.ok(phpCfg.includes('SCRIPT_FILENAME $realpath_root$fastcgi_script_name;'));

  const redirCfg = generateNginxServerBlock(makeDraft({ mode: 'redirect', redirectCode: 302 }));
  assert.ok(redirCfg.includes('return 302 https://target.example.com$request_uri;'));
});

test('generateCaddySiteBlock and upsert/remove keep other blocks intact', () => {
  const existing = [
    '{',
    '    email admin@example.com',
    '}',
    '',
    'manual.example.com {',
    '    reverse_proxy 127.0.0.1:8080',
    '}',
    '',
  ].join('\n');

  const id = makeCaddySiteId(['app.example.com']);
  const block1 = generateCaddySiteBlock(makeDraft({ engine: 'caddy', domains: ['app.example.com'] }), id);
  const added = upsertCaddySiteInContent(existing, id, block1);
  assert.ok(added.includes('manual.example.com {'));
  assert.ok(added.includes(`# BEGIN BOBA SITE ${id}`));
  assert.ok(added.includes('reverse_proxy http://127.0.0.1:3000'));

  const block2 = generateCaddySiteBlock(
    makeDraft({ engine: 'caddy', domains: ['app.example.com'], upstreamUrl: 'http://127.0.0.1:4000' }),
    id,
  );
  const updated = upsertCaddySiteInContent(added, id, block2);
  assert.equal((updated.match(/BEGIN BOBA SITE/g) || []).length, 1);
  assert.ok(updated.includes('http://127.0.0.1:4000'));
  assert.ok(!updated.includes('http://127.0.0.1:3000'));

  const removed = removeCaddySiteFromContent(updated, id);
  assert.ok(removed.includes('manual.example.com {'));
  assert.ok(!removed.includes('BEGIN BOBA SITE'));
});

test('parseNginxSiteContent parses proxy, SSL, and BOBA marker accurately', () => {
  const content = [
    '# Managed by BOBA',
    'server {',
    '    listen 80;',
    '    server_name api.example.com www.api.example.com _;',
    '    return 301 https://$host$request_uri;',
    '}',
    'server {',
    '    listen 443 ssl;',
    '    server_name api.example.com;',
    '    ssl_certificate /etc/letsencrypt/live/api.example.com/fullchain.pem;',
    '    ssl_certificate_key /etc/letsencrypt/live/api.example.com/privkey.pem;',
    '    client_max_body_size 100M;',
    '    gzip on;',
    '    add_header X-Frame-Options "SAMEORIGIN";',
    '    location / {',
    '        proxy_pass http://127.0.0.1:3001;',
    '        proxy_set_header Upgrade $http_upgrade;',
    '    }',
    '}',
  ].join('\n');

  const site = parseNginxSiteContent(content, `${NGINX_SITES_AVAILABLE}/api.example.com`, true);
  assert.equal(site.engine, 'nginx');
  assert.equal(site.enabled, true);
  assert.deepEqual(site.domains, ['api.example.com', 'www.api.example.com']);
  assert.equal(site.mode, 'proxy');
  assert.equal(site.upstreamUrl, 'http://127.0.0.1:3001');
  assert.equal(site.sslEnabled, true);
  assert.equal(site.forceHttps, true);
  assert.equal(site.websocketSupport, true);
  assert.equal(site.gzipEnabled, true);
  assert.equal(site.securityHeaders, true);
  assert.equal(site.clientMaxBodySize, '100M');
  assert.equal(site.isManagedByBoba, true);
});

test('parseCaddyBlocks skips global options and snippets while parsing sites', () => {
  const caddy = [
    '{',
    '    email ops@example.com',
    '}',
    '',
    '(security_hdr) {',
    '    header X-Content-Type-Options "nosniff"',
    '}',
    '',
    '# BEGIN BOBA SITE app-example-com',
    '# Managed by BOBA',
    'app.example.com, www.app.example.com {',
    '    encode zstd gzip',
    '    request_body {',
    '        max_size 50MB',
    '    }',
    '    reverse_proxy http://127.0.0.1:5000',
    '}',
    '# END BOBA SITE app-example-com',
    '',
    'http://local.test {',
    '    root * /var/www/local',
    '    file_server',
    '}',
  ].join('\n');

  const sites = parseCaddyBlocks(caddy);
  assert.equal(sites.length, 2);
  assert.equal(sites[0]!.id, 'app-example-com');
  assert.equal(sites[0]!.isManagedByBoba, true);
  assert.deepEqual(sites[0]!.domains, ['app.example.com', 'www.app.example.com']);
  assert.equal(sites[0]!.mode, 'proxy');
  assert.equal(sites[0]!.upstreamUrl, 'http://127.0.0.1:5000');
  assert.equal(sites[0]!.sslEnabled, true);
  assert.equal(sites[0]!.clientMaxBodySize, '50M');
  assert.equal(sites[1]!.mode, 'static');
  assert.equal(sites[1]!.sslEnabled, false);
});

test('parseCertbotCertificates classifies valid, expiring, and expired certs', () => {
  const now = Date.parse('2027-01-02T00:00:00Z');
  const out = [
    'Found the following certs:',
    '  Certificate Name: valid.example.com',
    '    Domains: valid.example.com www.valid.example.com',
    '    Key Type: ECDSA',
    '    Expiry Date: 2027-03-10 00:00:00+00:00 (VALID: 67 days)',
    '    Certificate Path: /etc/letsencrypt/live/valid.example.com/fullchain.pem',
    '    Private Key Path: /etc/letsencrypt/live/valid.example.com/privkey.pem',
    '  Certificate Name: soon.example.com',
    '    Domains: soon.example.com',
    '    Expiry Date: 2027-01-10 00:00:00+00:00 (VALID: 8 days)',
    '    Certificate Path: /etc/letsencrypt/live/soon.example.com/fullchain.pem',
    '    Private Key Path: /etc/letsencrypt/live/soon.example.com/privkey.pem',
    '  Certificate Name: old.example.com',
    '    Domains: old.example.com',
    '    Expiry Date: 2026-12-20 00:00:00+00:00 (INVALID: EXPIRED)',
    '    Certificate Path: /etc/letsencrypt/live/old.example.com/fullchain.pem',
    '    Private Key Path: /etc/letsencrypt/live/old.example.com/privkey.pem',
  ].join('\n');

  const certs = parseCertbotCertificates(out, now);
  assert.equal(certs.length, 3);
  assert.equal(certs[0]!.status, 'valid');
  assert.equal(certs[0]!.keyType, 'ECDSA');
  assert.equal(certs[1]!.status, 'expiring');
  assert.equal(certs[1]!.daysLeft, 8);
  assert.equal(certs[2]!.status, 'expired');
});

test('parseUpstreamHints ignores ssh/http/dns ports and extracts listening apps', () => {
  const ssOut = [
    'State  Recv-Q Send-Q Local Address:Port Peer Address:Port Process',
    'LISTEN 0 128 0.0.0.0:22 0.0.0.0:* users:(("sshd",pid=500,fd=3))',
    'LISTEN 0 511 0.0.0.0:80 0.0.0.0:* users:(("nginx",pid=600,fd=6))',
    'LISTEN 0 511 127.0.0.1:3000 0.0.0.0:* users:(("node",pid=700,fd=19))',
    'LISTEN 0 511 [::]:8080 [::]:* users:(("docker-proxy",pid=800,fd=4))',
  ].join('\n');

  const hints = parseUpstreamHints(ssOut);
  assert.equal(hints.length, 2);
  assert.equal(hints[0]!.port, 3000);
  assert.equal(hints[0]!.address, 'http://127.0.0.1:3000');
  assert.equal(hints[1]!.port, 8080);
});

test('parseProxyStatus combines sections end-to-end', () => {
  const raw = [
    '---ENGINES---',
    'NGINX_INSTALLED=1',
    'NGINX_VERSION=nginx version: nginx/1.24.0',
    'NGINX_ACTIVE=1',
    'NGINX_LAYOUT=debian',
    'CADDY_INSTALLED=0',
    'CADDY_ACTIVE=0',
    'APACHE_ACTIVE=1',
    'CERTBOT_INSTALLED=1',
    'CERTBOT_VERSION=certbot 2.9.0',
    'CERTBOT_NGINX=1',
    'RENEWAL_TIMER=1',
    'ACCESS_DENIED=0',
    '---END_ENGINES---',
    '---NGINX_TEST---',
    'RC=0',
    'nginx: configuration file /etc/nginx/nginx.conf test is successful',
    '---END_NGINX_TEST---',
    '---NGINX_ENABLED_LIST---',
    'app.conf',
    '---END_NGINX_ENABLED_LIST---',
    '---NGINX_SITES_AVAILABLE---',
    `<<<FILE:${NGINX_SITES_AVAILABLE}/app.conf>>>`,
    generateNginxServerBlock(makeDraft({ siteName: 'app.conf' })),
    '<<<END_FILE>>>',
    `<<<FILE:${NGINX_SITES_AVAILABLE}/disabled.conf>>>`,
    generateNginxServerBlock(makeDraft({ siteName: 'disabled.conf', domains: ['off.example.com'] })),
    '<<<END_FILE>>>',
    '---END_NGINX_SITES_AVAILABLE---',
    '---PHP_FPM---',
    '/run/php/php8.3-fpm.sock',
    '---END_PHP_FPM---',
    '---RAW_FILES---',
    '/etc/nginx/nginx.conf',
    `${NGINX_SITES_AVAILABLE}/app.conf`,
    '---END_RAW_FILES---',
  ].join('\n');

  const status = parseProxyStatus(raw);
  assert.equal(status.primaryEngine, 'nginx');
  assert.equal(status.nginxLayout, 'debian');
  assert.equal(status.nginxConfigOk, true);
  assert.equal(status.apacheActive, true);
  assert.equal(status.sites.length, 2);
  assert.equal(status.sites[0]!.enabled, true);
  assert.equal(status.sites[1]!.enabled, false);
  assert.deepEqual(status.phpFpmSockets, ['/run/php/php8.3-fpm.sock']);
});

test('parseProxyBackupsList parses BusyBox and GNU ls -lh lines', () => {
  const out = [
    `-rw-r--r-- 1 root root 12.3K Jan 2 10:00 ${PROXY_BACKUP_DIR}/proxy-backup-20270102-100000.tar.gz`,
    `-rw-r--r-- 1 root root 14.1K Jan 2 12:00 ${PROXY_BACKUP_DIR}/proxy-backup-20270102-120000.tar.gz`,
  ].join('\n');
  const items = parseProxyBackupsList(out);
  assert.equal(items.length, 2);
  assert.equal(items[0]!.filename, 'proxy-backup-20270102-120000.tar.gz');
  assert.equal(items[0]!.size, '14.1K');
});

test('command builders enforce base64 safety, rollback, and tar archive guards', () => {
  const upsert = buildUpsertNginxSiteCommand(makeDraft(), 'debian', false);
  assert.ok(upsert.includes('base64 -d'));
  assert.ok(upsert.includes('PROXY_TEST_FAILED'));
  assert.ok(upsert.includes('PROXY_SAVED_OK'));
  assert.ok(upsert.includes(NGINX_SITES_ENABLED));

  const upsertConfd = buildUpsertNginxSiteCommand(makeDraft({ siteName: 'api' }), 'confd', true);
  assert.ok(upsertConfd.includes(`${NGINX_CONF_D}/api.conf`));
  assert.ok(upsertConfd.includes('sudo '));

  const restore = buildProxyRestoreBackupCommand('proxy-backup-20270102-100000.tar.gz', 'nginx', true);
  assert.ok(restore.includes("grep -Eq '^[hcbps]'"));
  assert.ok(restore.includes('BAD_LINK='));
  assert.ok(restore.includes('unsafe_symlink'));
  assert.ok(restore.includes('ARCHIVE_INVALID'));
  assert.ok(restore.includes('BACKUP_RESTORED_OK'));
  assert.ok(restore.includes('sudo -n test -f "$ROLLBACK"'));

  assert.ok(upsertConfd.includes('sudo -n '));

  assert.throws(() => buildProxyRestoreBackupCommand('../evil.tar.gz', 'nginx'));
  assert.throws(() => buildCertbotIssueCommand({
    domains: ['*.example.com'],
    email: 'ops@example.com',
    method: 'nginx',
    redirectHttps: true,
  }));
  assert.throws(() => buildSaveRawConfigCommand('/etc/shadow', 'x', 'nginx'));

  const certCmd = buildCertbotIssueCommand({
    domains: ['app.example.com'],
    email: 'ops@example.com',
    method: 'nginx',
    redirectHttps: true,
    staging: true,
  });
  assert.ok(certCmd.includes('--staging'));
  assert.ok(certCmd.includes('CERTBOT_OK'));
});

test('all generated shell scripts pass bash -n syntax check (when bash is available)', () => {
  const gitBashCandidates = [
    'C:\\Program Files\\Git\\bin\\bash.exe',
    'bash',
  ];
  const bashBin = gitBashCandidates.find((c) => c === 'bash' || existsSync(c));
  if (!bashBin) return;

  const sampleCaddy = '# BEGIN BOBA SITE app-example-com\napp.example.com {\n    reverse_proxy http://127.0.0.1:3000\n}\n# END BOBA SITE app-example-com\n';
  const scripts: Array<[string, string]> = [
    ['status', buildProxyStatusCommand(false)],
    ['status_sudo', buildProxyStatusCommand(true)],
    ['upsert_nginx_debian', buildUpsertNginxSiteCommand(makeDraft(), 'debian', true)],
    ['upsert_nginx_confd', buildUpsertNginxSiteCommand(makeDraft({ mode: 'php' }), 'confd', false)],
    ['toggle_nginx_enable', buildToggleNginxSiteCommand({ filename: 'app.conf', configPath: `${NGINX_SITES_AVAILABLE}/app.conf`, enabled: false }, 'debian', true, true)],
    ['toggle_nginx_disable_confd', buildToggleNginxSiteCommand({ filename: 'app.conf', configPath: `${NGINX_CONF_D}/app.conf`, enabled: true }, 'confd', false, false)],
    ['delete_nginx', buildDeleteNginxSiteCommand({ filename: 'app.conf', configPath: `${NGINX_SITES_AVAILABLE}/app.conf` }, 'debian', true)],
    ['save_raw_nginx', buildSaveRawConfigCommand('/etc/nginx/nginx.conf', 'events {}\n', 'nginx', true)],
    ['save_raw_caddy', buildSaveRawConfigCommand(CADDYFILE_PATH, sampleCaddy, 'caddy', true)],
    ['upsert_caddy', buildUpsertCaddySiteCommand(sampleCaddy, makeDraft({ engine: 'caddy' }), 'app-example-com', true)],
    ['delete_caddy', buildDeleteCaddySiteCommand(sampleCaddy, 'app-example-com', true)],
    ['install_nginx', buildInstallProxyCommand('nginx', true, true)],
    ['install_caddy', buildInstallProxyCommand('caddy', true, true)],
    ['service_reload', buildProxyServiceCommand('nginx', 'reload', true)],
    ['service_test', buildProxyServiceCommand('caddy', 'test', false)],
    ['certbot_issue', buildCertbotIssueCommand({ domains: ['app.example.com'], email: 'ops@example.com', method: 'webroot', webrootPath: '/var/www/html', redirectHttps: false }, true)],
    ['certbot_renew', buildCertbotRenewCommand(true, 'app.example.com', true)],
    ['certbot_delete', buildCertbotDeleteCommand('app.example.com', true)],
    ['log_nginx', buildProxyLogCommand('nginx_error', 200, true)],
    ['backup_list', buildProxyListBackupsCommand(true)],
    ['backup_create', buildProxyCreateBackupCommand(true)],
    ['backup_restore_nginx', buildProxyRestoreBackupCommand('proxy-backup-20270102-100000.tar.gz', 'nginx', true)],
    ['backup_restore_caddy', buildProxyRestoreBackupCommand('proxy-backup-20270102-100000.tar.gz', 'caddy', false)],
    ['backup_delete', buildProxyDeleteBackupCommand('proxy-backup-20270102-100000.tar.gz', true)],
  ];

  for (const [name, script] of scripts) {
    try {
      execFileSync(bashBin, ['-n'], { input: script, encoding: 'utf8', stdio: ['pipe', 'pipe', 'pipe'] });
    } catch (err: any) {
      assert.fail(`bash -n gagal untuk ${name}: ${err?.stderr || err?.message}`);
    }
  }
});

test('audit regression tests: sudo -n, http.d, Caddy prefix IDs, redirect round-trip, multi-server, IPv4-mapped hints, and chunked writes', () => {
  // 1. Strict validators reject trailing newline, all-numeric TLD, .boba-bak, and //
  assert.equal(isValidDomainName('999.999.999.999'), false);
  assert.equal(isValidDomainName('example.com\n'), false);
  assert.equal(isValidNginxSiteName('app.conf.boba-bak'), false);
  assert.equal(isValidRemoteAbsPath('/etc/nginx//nginx.conf'), false);
  assert.equal(isValidRemoteAbsPath('/etc/nginx/./nginx.conf'), false);

  // 2. Alpine http.d layout & non-interactive sudo -n
  const statusCmd = buildProxyStatusCommand(true, { includeCertbot: false });
  assert.ok(statusCmd.includes('sudo -n '));
  assert.ok(statusCmd.includes('/etc/nginx/http.d'));
  assert.ok(statusCmd.includes('CERTBOT_SKIPPED=1'));
  const skippedStatus = parseProxyStatus(
    '---ENGINES---\nNGINX_INSTALLED=1\nNGINX_LAYOUT=http.d\nIPV6_AVAILABLE=0\nSUDO_REQUIRED=1\n---END_ENGINES---\n---CERTBOT---\nCERTBOT_SKIPPED=1\n---END_CERTBOT---',
  );
  assert.equal(skippedStatus.nginxLayout, 'http.d');
  assert.equal(skippedStatus.ipv6Available, false);
  assert.equal(skippedStatus.sudoRequired, true);
  assert.equal(skippedStatus.certbotSkipped, true);

  // 3. Caddy prefix-colliding IDs (`app` must not match `app-api`)
  const caddyDual = [
    '# BEGIN BOBA SITE app-api',
    BOBA_SITE_MARKER,
    'api.example.com {',
    '    reverse_proxy http://127.0.0.1:4000',
    '}',
    '# END BOBA SITE app-api',
    '',
    '# BEGIN BOBA SITE app',
    BOBA_SITE_MARKER,
    'app.example.com {',
    '    reverse_proxy http://127.0.0.1:3000',
    '}',
    '# END BOBA SITE app',
  ].join('\n');
  const removedApp = removeCaddySiteFromContent(caddyDual, 'app');
  assert.ok(removedApp.includes('api.example.com'));
  assert.equal(removedApp.includes('app.example.com'), false);
  const replacedApp = upsertCaddySiteInContent(
    caddyDual,
    'app',
    '# BEGIN BOBA SITE app\nnew.example.com {\n}\n# END BOBA SITE app',
  );
  assert.ok(replacedApp.includes('api.example.com'));
  assert.ok(replacedApp.includes('new.example.com'));
  assert.notEqual(makeCaddySiteId(['app.example.com']), makeCaddySiteId(['app-example.com']));

  // 4. Redirect round-trip (Nginx & Caddy)
  const ngxRedir = generateNginxServerBlock(
    makeDraft({ mode: 'redirect', redirectTarget: 'https://target.example.com/', redirectCode: 301 }),
    { ipv6Enabled: false },
  );
  assert.equal(ngxRedir.includes('listen [::]:80;'), false);
  const parsedNgxRedir = parseNginxSiteContent(ngxRedir, `${NGINX_SITES_AVAILABLE}/r.conf`, true);
  assert.equal(parsedNgxRedir.redirectTarget, 'https://target.example.com');
  assert.equal(validateSiteDraft({ ...makeDraft({ mode: 'redirect', redirectTarget: parsedNgxRedir.redirectTarget!, redirectCode: 301 }) }).length, 0);

  const caddyRedir = generateCaddySiteBlock(
    makeDraft({ engine: 'caddy', mode: 'redirect', redirectTarget: 'https://target.example.com/', redirectCode: 302 }),
    'redir-site',
  );
  assert.ok(caddyRedir.includes('redir https://target.example.com{uri} temporary'));
  const parsedCaddyRedir = parseCaddyBlocks(caddyRedir);
  assert.equal(parsedCaddyRedir[0]?.redirectTarget, 'https://target.example.com');

  // 5. Static mode allows /.well-known/acme-challenge/, HTTPS upstream sets proxy_ssl_server_name
  const staticCfg = generateNginxServerBlock(makeDraft({ mode: 'static' }));
  assert.ok(staticCfg.includes('(?!well-known)'));
  const httpsProxyCfg = generateNginxServerBlock(makeDraft({ upstreamUrl: 'https://upstream.example.com:8443' }));
  assert.ok(httpsProxyCfg.includes('proxy_ssl_server_name on;'));
  assert.ok(httpsProxyCfg.includes('$boba_conn'));

  // 6. Multi-server Nginx, listen 8443 ssl, comment stripping
  const multiServer = [
    'proxy_cache_path /tmp/cache levels=1:2 keys_zone=mycache:10m;',
    'server {',
    '    listen 8443 ssl;',
    '    server_name one.example.com; # inline comment',
    '    proxy_pass http://127.0.0.1:3001;',
    '}',
    'server {',
    '    listen 80; # not ssl',
    '    server_name two.example.com;',
    '    root /var/www/two;',
    '}',
  ].join('\n');
  const parsedMulti = parseNginxSiteContent(multiServer, `${NGINX_CONF_D}/multi.conf`, true);
  assert.equal(parsedMulti.serverBlockCount, 2);
  assert.equal(parsedMulti.sslEnabled, true);
  assert.deepEqual(parsedMulti.domains, ['one.example.com', 'two.example.com']);

  // 7. IPv4-mapped & IPv6-only upstream hints + Certbot UTC & INVALID: TEST_CERT
  const hints = parseUpstreamHints(
    'LISTEN 0 511 [::ffff:127.0.0.1]:3000 *:* users:(("node",pid=100,fd=1))\nLISTEN 0 511 [::1]:4000 [::]:* users:(("go",pid=101,fd=2))',
  );
  assert.equal(hints.find((h) => h.port === 3000)?.address, 'http://127.0.0.1:3000');
  assert.equal(hints.find((h) => h.port === 4000)?.address, 'http://[::1]:4000');

  const certs = parseCertbotCertificates(
    'Certificate Name: test.example.com\nDomains: test.example.com\nExpiry Date: 2027-04-01 12:00:00 UTC (INVALID: TEST_CERT)\nCertificate Path: /etc/letsencrypt/live/test/fullchain.pem\nPrivate Key Path: /etc/letsencrypt/live/test/privkey.pem',
    Date.parse('2027-01-02T00:00:00Z'),
  );
  assert.equal(certs[0]?.status, 'invalid');
  assert.ok((certs[0]?.daysLeft ?? 0) > 80);

  // 8. Chunked raw config save stays well under Linux MAX_ARG_STRLEN
  const bigConfig = `${'# comment line\n'.repeat(5000)}events {}\n`;
  const chunks = buildChunkedSaveRawConfigCommands('/etc/nginx/nginx.conf', bigConfig, 'nginx', true);
  assert.ok(chunks.length >= 3);
  for (const c of chunks) {
    assert.ok(c.length < 70_000);
  }
  assert.ok(chunks[chunks.length - 1]!.includes('PROXY_SAVED_OK'));

  // 9. Verify real awk symlink validation extracted from buildProxyRestoreBackupCommand
  const bashBin = ['C:\\Program Files\\Git\\bin\\bash.exe', 'bash'].find((c) => c === 'bash' || existsSync(c));
  if (bashBin) {
    const restoreScript = buildProxyRestoreBackupCommand('proxy-backup-20270102-100000.tar.gz', 'nginx', false);
    const awkLine = restoreScript.split('\n').find((l) => l.startsWith('BAD_LINK='));
    assert.ok(awkLine);
    const awkMatch = awkLine.match(/awk '([^']+)'/);
    assert.ok(awkMatch);
    const listing = [
      'lrwxrwxrwx 1 root root 34 Jan 2 10:00 nginx/sites-enabled/app.conf -> /etc/nginx/sites-available/app.conf',
      'lrwxrwxrwx 1 root root 28 Jan 2 10:00 nginx/sites-enabled/api.conf -> ../sites-available/api.conf',
      'lrwxrwxrwx 1 root root 40 Jan 2 10:00 nginx/modules-enabled/50-mod.conf -> /usr/share/nginx/modules-available/50-mod.conf',
      'lrwxrwxrwx 1 root root 11 Jan 2 10:00 nginx/sites-enabled/evil.conf -> /etc/shadow',
      'lrwxrwxrwx 1 root root 20 Jan 2 10:00 nginx/sites-enabled/esc.conf -> ../../etc/passwd',
      'lrwxrwxrwx 1 root root 30 Jan 2 10:00 nginx/conf.d/bad.conf -> /etc/nginx/sites-available/a.conf',
      '-rw-r--r-- 1 root root 12 Jan 2 10:00 nginx/nginx.conf',
    ].join('\n');
    const flagged = execFileSync(bashBin, ['-c', `awk '${awkMatch[1]}'`], {
      input: listing,
      encoding: 'utf8',
    }).trim().split('\n').filter(Boolean);
    assert.equal(flagged.length, 3);
    assert.ok(flagged.some((l) => l.includes('evil.conf')));
    assert.ok(flagged.some((l) => l.includes('esc.conf')));
    assert.ok(flagged.some((l) => l.includes('conf.d/bad.conf')));
  }
});
