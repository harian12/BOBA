import {
  createSafeNonce,
  encodeUtf8Base64,
  isValidComposeProjectName,
  isValidDockerRef,
  isValidRemoteAbsPath,
  shellQuote,
  splitBase64Chunks,
} from './shellSafe.ts';

// ==================== TYPES ====================

export type ComposeBinaryMode = 'plugin_v2' | 'standalone_v1' | 'none';

export type ComposeAction =
  | 'up'
  | 'up_build'
  | 'pull'
  | 'restart'
  | 'stop'
  | 'down'
  | 'down_volumes'
  | 'config_test';

export interface DockerComposeStack {
  name: string;
  status: string;
  runningCount: number;
  totalCount: number;
  configFiles: string[];
  workingDir: string;
  source: 'runtime' | 'disk' | 'both';
}

export interface DockerComposeServiceStatus {
  service: string;
  containerName: string;
  image: string;
  state: string;
  status: string;
  ports: string;
  health?: string;
}

export type ImageUpdateStatus =
  | 'idle'
  | 'checking'
  | 'up_to_date'
  | 'update_available'
  | 'local_only'
  | 'error';

export interface ComposeImageCheckResult {
  image: string;
  localDigest?: string;
  remoteDigest?: string;
  status: ImageUpdateStatus;
  error?: string;
}

export interface DockerComposeStatus {
  dockerBin: string;
  composeMode: ComposeBinaryMode;
  composeVersion: string;
  pkgManager: 'apt' | 'dnf' | 'yum' | 'apk' | 'pacman' | 'unknown';
  sudoRequired: boolean;
  permissionDenied: boolean;
  stacks: DockerComposeStack[];
}

export interface ComposePreset {
  id: string;
  label: string;
  description: string;
  defaultDir: string;
  defaultProject: string;
  yamlTemplate: string;
  envTemplate?: string;
}

export interface ReadComposeFilesResult {
  yaml: string;
  env: string;
  envExists: boolean;
  yamlTruncated: boolean;
  envTruncated: boolean;
}

export interface ComposeReadRequest {
  command: string;
  nonce: string;
}

export interface NonceStreamCommand {
  command: string;
  nonce: string;
  sudoPromptTag: string;
  authOkMarker: string;
  exitPrefix: string;
}

// ==================== CONSTANTS ====================

export const COMPOSE_MARKER_META = '===BOBA_COMPOSE_META===';
export const COMPOSE_MARKER_LS = '===BOBA_COMPOSE_LS===';
export const COMPOSE_MARKER_LABELS = '===BOBA_COMPOSE_PS_LABELS===';
export const COMPOSE_MARKER_DISK = '===BOBA_COMPOSE_DISK===';
export const COMPOSE_MARKER_SERVICES_JSON = '===BOBA_COMPOSE_SVC_JSON===';
export const COMPOSE_MARKER_SERVICES_TSV = '===BOBA_COMPOSE_SVC_TSV===';
export const COMPOSE_MARKER_YAML = '===BOBA_COMPOSE_YAML===';
export const COMPOSE_MARKER_ENV_EXISTS = '===BOBA_COMPOSE_ENV_EXISTS===';
export const COMPOSE_MARKER_ENV = '===BOBA_COMPOSE_ENV===';
export const COMPOSE_MARKER_IMG_CHECK = '===BOBA_COMPOSE_IMG_CHECK===';

export const DEFAULT_COMPOSE_SCAN_DIRS = ['/opt', '/srv', '/var/www', '/root', '/home'];
export const MAX_COMPOSE_YAML_BYTES = 524_288;
export const MAX_COMPOSE_ENV_BYTES = 131_072;
const B64_CHUNK_SIZE = 48_000;

export const COMPOSE_PRESETS: ComposePreset[] = [
  {
    id: 'nginx_static',
    label: 'Nginx Static Web',
    description: 'Web server Nginx ringan untuk HTML/SPA statis di port 8080.',
    defaultDir: '/opt/static-web',
    defaultProject: 'static-web',
    yamlTemplate: `services:
  web:
    image: nginx:alpine
    container_name: static-web
    restart: unless-stopped
    ports:
      - "127.0.0.1:8080:80"
    volumes:
      - ./html:/usr/share/nginx/html:ro
`,
  },
  {
    id: 'postgres',
    label: 'PostgreSQL 16',
    description: 'Database PostgreSQL persisten dengan bind hanya ke localhost.',
    defaultDir: '/opt/postgres-db',
    defaultProject: 'postgres-db',
    yamlTemplate: `services:
  db:
    image: postgres:16-alpine
    container_name: postgres-db
    restart: unless-stopped
    environment:
      POSTGRES_DB: \${POSTGRES_DB}
      POSTGRES_USER: \${POSTGRES_USER}
      POSTGRES_PASSWORD: \${POSTGRES_PASSWORD}
    ports:
      - "127.0.0.1:5432:5432"
    volumes:
      - pgdata:/var/lib/postgresql/data
    healthcheck:
      test: ["CMD-SHELL", "pg_isready -U \${POSTGRES_USER} -d \${POSTGRES_DB}"]
      interval: 10s
      timeout: 5s
      retries: 5

volumes:
  pgdata:
`,
    envTemplate: `POSTGRES_DB=appdb
POSTGRES_USER=appuser
POSTGRES_PASSWORD=GANTI_PASSWORD_KUAT_DI_SINI
`,
  },
  {
    id: 'redis',
    label: 'Redis 7 Cache',
    description: 'Redis dengan autentikasi password dan persistensi AOF.',
    defaultDir: '/opt/redis-cache',
    defaultProject: 'redis-cache',
    yamlTemplate: `services:
  redis:
    image: redis:7-alpine
    container_name: redis-cache
    restart: unless-stopped
    command: ["redis-server", "--appendonly", "yes", "--requirepass", "\${REDIS_PASSWORD}"]
    ports:
      - "127.0.0.1:6379:6379"
    volumes:
      - redisdata:/data
    healthcheck:
      test: ["CMD", "redis-cli", "-a", "\${REDIS_PASSWORD}", "ping"]
      interval: 10s
      timeout: 5s
      retries: 5

volumes:
  redisdata:
`,
    envTemplate: `REDIS_PASSWORD=GANTI_PASSWORD_REDIS_DI_SINI
`,
  },
  {
    id: 'wordpress',
    label: 'WordPress + MariaDB',
    description: 'Stack CMS WordPress lengkap dengan database MariaDB terisolasi.',
    defaultDir: '/opt/wordpress',
    defaultProject: 'wordpress',
    yamlTemplate: `services:
  db:
    image: mariadb:11
    restart: unless-stopped
    environment:
      MARIADB_DATABASE: \${DB_NAME}
      MARIADB_USER: \${DB_USER}
      MARIADB_PASSWORD: \${DB_PASSWORD}
      MARIADB_ROOT_PASSWORD: \${DB_ROOT_PASSWORD}
    volumes:
      - db_data:/var/lib/mysql
    healthcheck:
      test: ["CMD", "healthcheck.sh", "--connect", "--innodb_initialized"]
      interval: 15s
      timeout: 5s
      retries: 5

  wordpress:
    image: wordpress:php8.3-apache
    restart: unless-stopped
    depends_on:
      db:
        condition: service_healthy
    ports:
      - "127.0.0.1:8081:80"
    environment:
      WORDPRESS_DB_HOST: db:3306
      WORDPRESS_DB_NAME: \${DB_NAME}
      WORDPRESS_DB_USER: \${DB_USER}
      WORDPRESS_DB_PASSWORD: \${DB_PASSWORD}
    volumes:
      - wp_data:/var/www/html

volumes:
  db_data:
  wp_data:
`,
    envTemplate: `DB_NAME=wordpress
DB_USER=wp_user
DB_PASSWORD=GANTI_PASSWORD_WP_DI_SINI
DB_ROOT_PASSWORD=GANTI_PASSWORD_ROOT_DI_SINI
`,
  },
  {
    id: 'node_app',
    label: 'Node.js / Generic App',
    description: 'Template layanan aplikasi web generic berbasis image Node 22.',
    defaultDir: '/opt/my-app',
    defaultProject: 'my-app',
    yamlTemplate: `services:
  app:
    image: node:22-alpine
    container_name: my-app
    restart: unless-stopped
    working_dir: /app
    command: ["sh", "-c", "node server.js"]
    environment:
      NODE_ENV: production
      PORT: "3000"
      APP_SECRET: \${APP_SECRET}
    ports:
      - "127.0.0.1:3000:3000"
    volumes:
      - ./app:/app:ro
`,
    envTemplate: `APP_SECRET=GANTI_SECRET_APLIKASI_DI_SINI
`,
  },
];

// ==================== HELPERS & VALIDATORS ====================

const SECRET_ENV_KEY_RE =
  /(PASSWORD|PASSWD|(^|_)PASS($|_)|(^|_)PWD($|_)|SECRET|TOKEN|API_?KEY|PRIVATE_?KEY|ACCESS_?KEY|SIGNING_?KEY|ENCRYPTION_?KEY|HMAC_?KEY|APP_?KEY|CLIENT_?SECRET|AUTH|CREDENTIAL|JWT|DSN|WEBHOOK|_KEY$)/i;

const CREDENTIAL_URI_RE = /\b[a-z][a-z0-9+.-]*:\/\/[^:\s/]+:[^@\s]+@/i;

export function getComposeStackKey(
  stack: Pick<DockerComposeStack, 'name' | 'workingDir' | 'configFiles'>,
): string {
  const dir = (stack.workingDir || (stack.configFiles[0] ? getParentDir(stack.configFiles[0]) : '')).replace(/\/+$/, '');
  return `${stack.name.toLowerCase()}::${dir}`;
}

export function isValidComposeFilePath(value: string): boolean {
  if (!isValidRemoteAbsPath(value)) return false;
  if (value.endsWith('/')) return false;
  return /\.(yml|yaml)$/i.test(value);
}

export function isValidComposeDirPath(value: string): boolean {
  return isValidRemoteAbsPath(value);
}

export function isValidComposeServiceName(value: string): boolean {
  if (!value || value !== value.trim() || /[\r\n\0]/.test(value)) return false;
  if (value.startsWith('-') || value.length > 63) return false;
  return /^[a-zA-Z0-9][a-zA-Z0-9_.\-]{0,62}$/.test(value);
}

export function getParentDir(absPath: string): string {
  const trimmed = absPath.trim().replace(/\/+$/, '');
  const idx = trimmed.lastIndexOf('/');
  if (idx <= 0) return '/';
  return trimmed.slice(0, idx);
}

export function getBaseName(absPath: string): string {
  const trimmed = absPath.trim().replace(/\/+$/, '');
  const idx = trimmed.lastIndexOf('/');
  return idx === -1 ? trimmed : trimmed.slice(idx + 1);
}

export function resolveRelativeComposePath(filePath: string, workingDir: string): string {
  const f = filePath.trim();
  if (f.startsWith('/')) return f;
  if (!workingDir || !workingDir.startsWith('/')) return f;
  const cleanedDir = workingDir.replace(/\/+$/, '');
  const cleanedFile = f.replace(/^\.\//, '');
  return `${cleanedDir}/${cleanedFile}`;
}

export function normalizeProjectName(raw: string): string {
  const cleaned = raw
    .toLowerCase()
    .replace(/[^a-z0-9_-]+/g, '-')
    .replace(/^[^a-z0-9]+/, '')
    .slice(0, 63);
  return cleaned || 'stack';
}

export function isEnvKeySensitive(key: string): boolean {
  return SECRET_ENV_KEY_RE.test(key.trim());
}

/**
 * Masks sensitive `.env` values including multiline quoted secrets (e.g. PEM keys)
 * and credential-bearing URI values (`*_URL` / `*_URI`).
 */
export function maskEnvSecrets(content: string): string {
  if (!content) return '';
  const lines = content.split(/\r?\n/);
  const out: string[] = [];
  let inMultilineSecretQuote: '"' | "'" | null = null;

  for (const line of lines) {
    if (inMultilineSecretQuote) {
      const q = inMultilineSecretQuote;
      const trimmedEnd = line.trimEnd();
      if (trimmedEnd.endsWith(q) && !trimmedEnd.endsWith(`\\${q}`)) {
        inMultilineSecretQuote = null;
        out.push(`********${q}`);
      } else {
        out.push('********');
      }
      continue;
    }

    const trimmed = line.trim();
    if (!trimmed || trimmed.startsWith('#')) {
      out.push(line);
      continue;
    }
    const eqIdx = line.indexOf('=');
    if (eqIdx <= 0) {
      out.push(line);
      continue;
    }
    const rawKey = line.slice(0, eqIdx);
    const cleanKey = rawKey.replace(/^\s*export\s+/, '').trim();
    const value = line.slice(eqIdx + 1);
    const valTrim = value.trim();
    if (!valTrim) {
      out.push(line);
      continue;
    }

    const sensitive = isEnvKeySensitive(cleanKey) || CREDENTIAL_URI_RE.test(valTrim);
    if (!sensitive) {
      out.push(line);
      continue;
    }

    // Detect unclosed single/double-quoted multiline value
    if (
      (valTrim.startsWith('"') && (valTrim.length === 1 || !valTrim.endsWith('"') || valTrim.endsWith('\\"'))) ||
      (valTrim.startsWith("'") && (valTrim.length === 1 || !valTrim.endsWith("'")))
    ) {
      inMultilineSecretQuote = valTrim[0] as '"' | "'";
      out.push(`${rawKey}=${inMultilineSecretQuote}********`);
    } else {
      out.push(`${rawKey}=********`);
    }
  }

  return out.join('\n');
}

export function countEnvSecretKeys(content: string): number {
  if (!content) return 0;
  let count = 0;
  let inMultilineQuote: '"' | "'" | null = null;
  for (const line of content.split(/\r?\n/)) {
    if (inMultilineQuote) {
      if (line.trimEnd().endsWith(inMultilineQuote)) inMultilineQuote = null;
      continue;
    }
    const trimmed = line.trim();
    if (!trimmed || trimmed.startsWith('#')) continue;
    const eqIdx = line.indexOf('=');
    if (eqIdx <= 0) continue;
    const cleanKey = line.slice(0, eqIdx).replace(/^\s*export\s+/, '').trim();
    const valTrim = line.slice(eqIdx + 1).trim();
    if (!valTrim) continue;
    if (isEnvKeySensitive(cleanKey) || CREDENTIAL_URI_RE.test(valTrim)) count++;
    if (valTrim.startsWith('"') && (valTrim.length === 1 || !valTrim.endsWith('"'))) inMultilineQuote = '"';
    else if (valTrim.startsWith("'") && (valTrim.length === 1 || !valTrim.endsWith("'"))) inMultilineQuote = "'";
  }
  return count;
}

export function stripAnsi(text: string): string {
  if (!text) return '';
  return text
    .replace(/\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)/g, '')
    .replace(/\x1b\[[0-?]*[ -/]*[@-~]/g, '')
    .replace(/\x1b[@-_]/g, '')
    .replace(/\r\n/g, '\n')
    .replace(/\r/g, '\n');
}

export function appendCappedOutput(current: string, chunk: string, maxChars = 200_000): string {
  const clean = stripAnsi(chunk);
  const next = current + clean;
  if (next.length <= maxChars) return next;
  return next.slice(next.length - maxChars);
}

export function parseCustomPaths(rawJson: string | null): string[] {
  if (!rawJson) return [];
  try {
    const parsed = JSON.parse(rawJson);
    if (!Array.isArray(parsed)) return [];
    return parsed
      .filter((item): item is string => typeof item === 'string')
      .map((s) => s.trim())
      .filter((s) => isValidRemoteAbsPath(s))
      .slice(0, 30);
  } catch {
    return [];
  }
}

export function isLocalOnlyImageRef(imageRef: string): boolean {
  const ref = imageRef.trim().toLowerCase();
  if (!ref || ref === '<none>' || ref.includes('<none>')) return true;
  if (ref.startsWith('sha256:')) return true;
  if (ref.startsWith('localhost/') || ref.startsWith('localhost:')) return true;
  return false;
}

// ==================== SHELL PREAMBLE HELPERS ====================

/**
 * Uses `sudo -n ` for non-interactive commands so password-protected sudo fails fast
 * instead of hanging until the 120s SSH command timeout.
 */
function sudoValFor(useSudo: boolean): string {
  return useSudo ? 'sudo -n ' : '';
}

function buildComposeProbePreamble(useSudo: boolean): string {
  const sudoVal = sudoValFor(useSudo);
  return [
    `SUDO=${shellQuote(sudoVal)}`,
    `_DOCKER=""`,
    `if command -v docker >/dev/null 2>&1; then _DOCKER="$(command -v docker)";`,
    `elif [ -x /usr/bin/docker ]; then _DOCKER="/usr/bin/docker";`,
    `elif [ -x /usr/local/bin/docker ]; then _DOCKER="/usr/local/bin/docker";`,
    `elif [ -x /snap/bin/docker ]; then _DOCKER="/snap/bin/docker"; fi`,
    `_MODE="none"`,
    `_VER=""`,
    `_COMP=""`,
    `if [ -n "$_DOCKER" ] && $SUDO"$_DOCKER" compose version >/dev/null 2>&1; then`,
    `  _MODE="plugin_v2"`,
    `  _COMP="$_DOCKER compose"`,
    `  _VER="$($SUDO"$_DOCKER" compose version --short 2>/dev/null || $SUDO"$_DOCKER" compose version 2>/dev/null | head -n 1)"`,
    `elif command -v docker-compose >/dev/null 2>&1; then`,
    `  _MODE="standalone_v1"`,
    `  _COMP="$(command -v docker-compose)"`,
    `  _VER="$($SUDO"$_COMP" version --short 2>/dev/null || $SUDO"$_COMP" version 2>/dev/null | head -n 1)"`,
    `elif [ -x /usr/local/bin/docker-compose ]; then`,
    `  _MODE="standalone_v1"`,
    `  _COMP="/usr/local/bin/docker-compose"`,
    `  _VER="$($SUDO"$_COMP" version --short 2>/dev/null || $SUDO"$_COMP" version 2>/dev/null | head -n 1)"`,
    `elif [ -x /usr/bin/docker-compose ]; then`,
    `  _MODE="standalone_v1"`,
    `  _COMP="/usr/bin/docker-compose"`,
    `  _VER="$($SUDO"$_COMP" version --short 2>/dev/null || $SUDO"$_COMP" version 2>/dev/null | head -n 1)"`,
    `elif [ -x /snap/bin/docker-compose ]; then`,
    `  _MODE="standalone_v1"`,
    `  _COMP="/snap/bin/docker-compose"`,
    `  _VER="$($SUDO"$_COMP" version --short 2>/dev/null || $SUDO"$_COMP" version 2>/dev/null | head -n 1)"`,
    `fi`,
  ].join('\n');
}

function buildComposeFileFlags(configFiles: string[]): string[] {
  const validFiles = configFiles.map((f) => f.trim()).filter((f) => isValidComposeFilePath(f));
  if (validFiles.length === 0) {
    throw new Error('Path file compose tidak valid atau bukan .yml/.yaml absolut.');
  }
  const flags: string[] = [];
  for (const f of validFiles) {
    flags.push('-f', shellQuote(f));
  }
  return flags;
}

function buildComposeExecSnippet(
  configFiles: string[],
  workingDir: string,
  projectName: string,
  subArgs: string,
  useSudo: boolean,
): string {
  const fileFlags = buildComposeFileFlags(configFiles).join(' ');
  const safeDir = isValidComposeDirPath(workingDir.trim())
    ? workingDir.trim()
    : getParentDir(configFiles[0]!.trim());
  const cleanProject = projectName.trim();
  const projectFlag =
    cleanProject && isValidComposeProjectName(cleanProject) ? `-p ${shellQuote(cleanProject)} ` : '';
  return [
    buildComposeProbePreamble(useSudo),
    `if [ "$_MODE" = "none" ]; then echo "Docker Compose tidak ditemukan di server."; exit 127; fi`,
    `cd ${shellQuote(safeDir)} || exit 1`,
    `if [ "$_MODE" = "plugin_v2" ]; then`,
    `  $SUDO"$_DOCKER" compose ${projectFlag}--project-directory ${shellQuote(safeDir)} ${fileFlags} ${subArgs}`,
    `else`,
    `  $SUDO"$_COMP" ${projectFlag}${fileFlags} ${subArgs}`,
    `fi`,
  ].join('\n');
}

/**
 * Wraps a PTY live-stream command with a random nonce prompt and auth-passed/exit markers
 * so untrusted container logs or build scripts can never trigger a sudo password write.
 */
export function buildNonceSudoStreamCommand(
  innerScript: string,
  useSudo: boolean,
  nonce: string = createSafeNonce('comp'),
): NonceStreamCommand {
  const sudoPromptTag = `[BOBA_SUDO_${nonce}]`;
  const authOkMarker = `__BOBA_AUTH_OK_${nonce}__`;
  const exitPrefix = `__BOBA_EXIT_${nonce}:`;
  const wrappedInner = [
    `printf '\\n%s\\n' ${shellQuote(authOkMarker)}`,
    `( ${innerScript}\n )`,
    `_BOBA_RC=$?`,
    `printf '\\n%s%s__\\n' ${shellQuote(exitPrefix)} "$_BOBA_RC"`,
    `exit "$_BOBA_RC"`,
  ].join('\n');
  const command = useSudo
    ? `sudo -p ${shellQuote(`${sudoPromptTag}: `)} sh -c ${shellQuote(wrappedInner)}`
    : `sh -c ${shellQuote(wrappedInner)}`;
  return { command, nonce, sudoPromptTag, authOkMarker, exitPrefix };
}

// ==================== COMMAND BUILDERS ====================

export function buildDetectAndListStacksCommand(options: {
  useSudo: boolean;
  scanDisk: boolean;
  customPaths?: string[];
}): string {
  const { useSudo, scanDisk, customPaths = [] } = options;
  const safeCustomPaths = customPaths
    .map((p) => p.trim())
    .filter((p) => isValidRemoteAbsPath(p))
    .filter((p) =>
      !scanDisk ||
      !DEFAULT_COMPOSE_SCAN_DIRS.some((base) => p === base || p.startsWith(`${base}/`)),
    )
    .slice(0, 30);

  const pruneExpr =
    `-type d \\( -name proc -o -name sys -o -name node_modules -o -name .git -o -name vendor -o -name .cache -o -name overlay2 \\) -prune -o`;
  const nameExpr =
    `-type f \\( -name 'compose.yaml' -o -name 'compose.yml' -o -name 'docker-compose.yaml' -o -name 'docker-compose.yml' \\) -print`;

  const lines = [
    buildComposeProbePreamble(useSudo),
    `_SUDO_REQ="0"`,
    ...(useSudo
      ? [`if ! sudo -n true 2>/dev/null; then _SUDO_REQ="1"; fi`]
      : []),
    `_PERM_DENIED="0"`,
    `if [ -n "$_DOCKER" ] && [ "$_SUDO_REQ" = "0" ]; then`,
    `  _PS_TEST="$($SUDO"$_DOCKER" ps -n 0 2>&1 || true)"`,
    `  case "$(printf '%s' "$_PS_TEST" | tr 'A-Z' 'a-z')" in *"permission denied"*) _PERM_DENIED="1" ;; esac`,
    `fi`,
    `_PKG="unknown"`,
    `if command -v apt-get >/dev/null 2>&1; then _PKG="apt";`,
    `elif command -v dnf >/dev/null 2>&1; then _PKG="dnf";`,
    `elif command -v yum >/dev/null 2>&1; then _PKG="yum";`,
    `elif command -v apk >/dev/null 2>&1; then _PKG="apk";`,
    `elif command -v pacman >/dev/null 2>&1; then _PKG="pacman"; fi`,
    `echo ${shellQuote(COMPOSE_MARKER_META)}`,
    `printf 'docker_bin=%s\\nmode=%s\\nversion=%s\\npkg_mgr=%s\\nsudo_required=%s\\npermission_denied=%s\\n' "$_DOCKER" "$_MODE" "$(printf '%s' "$_VER" | tr '\\r\\n' '  ')" "$_PKG" "$_SUDO_REQ" "$_PERM_DENIED"`,
    `echo ${shellQuote(COMPOSE_MARKER_LS)}`,
    `if [ "$_MODE" = "plugin_v2" ]; then`,
    `  $SUDO"$_DOCKER" compose ls -a --format json 2>/dev/null || true`,
    `fi`,
    `echo ${shellQuote(COMPOSE_MARKER_LABELS)}`,
    `if [ -n "$_DOCKER" ]; then`,
    `  $SUDO"$_DOCKER" ps -a --format '{{.ID}}\t{{.State}}\t{{.Label "com.docker.compose.project"}}\t{{.Label "com.docker.compose.project.working_dir"}}\t{{.Label "com.docker.compose.project.config_files"}}' 2>/dev/null || true`,
    `fi`,
    `echo ${shellQuote(COMPOSE_MARKER_DISK)}`,
  ];

  if (scanDisk) {
    for (const d of DEFAULT_COMPOSE_SCAN_DIRS) {
      const depth = d === '/home' || d === '/var/www' ? 4 : 3;
      lines.push(
        `if $SUDO test -d ${shellQuote(d)}; then`,
        `  $SUDO find ${shellQuote(d)} -xdev -maxdepth ${depth} ${pruneExpr} ${nameExpr} 2>/dev/null || true`,
        `fi`,
      );
    }
  }

  for (const cp of safeCustomPaths) {
    const q = shellQuote(cp);
    lines.push(
      `if $SUDO test -f ${q}; then`,
      `  printf '%s\\n' ${q}`,
      `elif $SUDO test -d ${q}; then`,
      `  $SUDO find ${q} -xdev -maxdepth 3 ${pruneExpr} ${nameExpr} 2>/dev/null || true`,
      `fi`,
    );
  }

  return lines.join('\n');
}

export function buildComposeServicesCommand(
  _mode: ComposeBinaryMode,
  stack: Pick<DockerComposeStack, 'name' | 'configFiles' | 'workingDir'>,
  useSudo: boolean,
): string {
  const safeDir = isValidComposeDirPath(stack.workingDir.trim())
    ? stack.workingDir.trim()
    : stack.configFiles[0]
      ? getParentDir(stack.configFiles[0].trim())
      : '/';
  const validFiles = stack.configFiles.map((f) => f.trim()).filter((f) => isValidComposeFilePath(f));
  const cleanName = stack.name.trim();
  const projectFilter = isValidComposeProjectName(cleanName) ? cleanName : '';

  const lines = [buildComposeProbePreamble(useSudo)];

  lines.push(`echo ${shellQuote(COMPOSE_MARKER_SERVICES_JSON)}`);
  if (validFiles.length > 0) {
    const fileFlags = validFiles.map((f) => `-f ${shellQuote(f)}`).join(' ');
    const pFlag = projectFilter ? `-p ${shellQuote(projectFilter)} ` : '';
    lines.push(
      `if [ "$_MODE" = "plugin_v2" ] && $SUDO test -d ${shellQuote(safeDir)}; then`,
      `  (cd ${shellQuote(safeDir)} && $SUDO"$_DOCKER" compose ${pFlag}--project-directory ${shellQuote(safeDir)} ${fileFlags} ps -a --format json 2>/dev/null) || true`,
      `fi`,
    );
  }

  lines.push(`echo ${shellQuote(COMPOSE_MARKER_SERVICES_TSV)}`);
  if (projectFilter) {
    const dirFilter =
      safeDir && safeDir !== '/'
        ? ` --filter ${shellQuote(`label=com.docker.compose.project.working_dir=${safeDir}`)}`
        : '';
    lines.push(
      `if [ -n "$_DOCKER" ]; then`,
      `  $SUDO"$_DOCKER" ps -a --filter ${shellQuote(`label=com.docker.compose.project=${projectFilter}`)}${dirFilter} --format '{{.Label "com.docker.compose.service"}}\t{{.Names}}\t{{.Image}}\t{{.State}}\t{{.Status}}\t{{.Ports}}' 2>/dev/null || true`,
      `fi`,
    );
  } else if (validFiles.length > 0) {
    lines.push(
      `if [ -n "$_DOCKER" ]; then`,
      `  $SUDO"$_DOCKER" ps -a --filter ${shellQuote(`label=com.docker.compose.project.working_dir=${safeDir}`)} --format '{{.Label "com.docker.compose.service"}}\t{{.Names}}\t{{.Image}}\t{{.State}}\t{{.Status}}\t{{.Ports}}' 2>/dev/null || true`,
      `fi`,
    );
  }

  return lines.join('\n');
}

export function buildComposeActionCommand(
  _mode: ComposeBinaryMode,
  stack: Pick<DockerComposeStack, 'name' | 'configFiles' | 'workingDir'>,
  action: ComposeAction,
  options?: { useSudo?: boolean; forLiveStream?: boolean },
): string {
  const useSudo = options?.useSudo ?? false;
  const forLiveStream = options?.forLiveStream ?? false;

  let subArgs = '';
  switch (action) {
    case 'up':
      subArgs = 'up -d --remove-orphans';
      break;
    case 'up_build':
      subArgs = 'up -d --build --remove-orphans';
      break;
    case 'pull':
      subArgs = 'pull';
      break;
    case 'restart':
      subArgs = 'restart';
      break;
    case 'stop':
      subArgs = 'stop';
      break;
    case 'down':
      subArgs = 'down';
      break;
    case 'down_volumes':
      subArgs = 'down --volumes';
      break;
    case 'config_test':
      subArgs = 'config -q';
      break;
    default:
      throw new Error(`Aksi compose tidak didukung: ${String(action)}`);
  }

  if (forLiveStream) {
    const inner = buildComposeExecSnippet(
      stack.configFiles,
      stack.workingDir,
      stack.name,
      subArgs,
      false,
    );
    return buildNonceSudoStreamCommand(inner, useSudo).command;
  }

  return buildComposeExecSnippet(stack.configFiles, stack.workingDir, stack.name, subArgs, useSudo);
}

export function buildComposeActionStream(
  stack: Pick<DockerComposeStack, 'name' | 'configFiles' | 'workingDir'>,
  action: ComposeAction,
  useSudo: boolean,
): NonceStreamCommand {
  let subArgs = '';
  switch (action) {
    case 'up':
      subArgs = 'up -d --remove-orphans';
      break;
    case 'up_build':
      subArgs = 'up -d --build --remove-orphans';
      break;
    case 'pull':
      subArgs = 'pull';
      break;
    case 'restart':
      subArgs = 'restart';
      break;
    case 'stop':
      subArgs = 'stop';
      break;
    case 'down':
      subArgs = 'down';
      break;
    case 'down_volumes':
      subArgs = 'down --volumes';
      break;
    case 'config_test':
      subArgs = 'config -q';
      break;
  }
  const inner = buildComposeExecSnippet(stack.configFiles, stack.workingDir, stack.name, subArgs, false);
  return buildNonceSudoStreamCommand(inner, useSudo);
}

export function buildComposeLogCommand(options: {
  mode: ComposeBinaryMode;
  stack: Pick<DockerComposeStack, 'name' | 'configFiles' | 'workingDir'>;
  service?: string;
  tailLines: number;
  follow: boolean;
  useSudo: boolean;
  forLiveStream?: boolean;
}): string {
  const safeTail = Math.max(20, Math.min(2000, Math.floor(Number(options.tailLines) || 100)));
  const followFlag = options.follow ? '-f ' : '';
  let serviceArg = '';
  if (options.service && options.service.trim()) {
    const svc = options.service.trim();
    if (!isValidComposeServiceName(svc)) {
      throw new Error('Nama service Docker Compose tidak valid.');
    }
    serviceArg = ` -- ${shellQuote(svc)}`;
  }

  const subArgs = `logs --no-color --tail ${safeTail} ${followFlag}${serviceArg}`.trim();
  if (options.forLiveStream) {
    const inner = buildComposeExecSnippet(
      options.stack.configFiles,
      options.stack.workingDir,
      options.stack.name,
      subArgs,
      false,
    );
    return buildNonceSudoStreamCommand(inner, options.useSudo).command;
  }

  return buildComposeExecSnippet(
    options.stack.configFiles,
    options.stack.workingDir,
    options.stack.name,
    subArgs,
    options.useSudo,
  );
}

export function buildComposeLogStream(options: {
  stack: Pick<DockerComposeStack, 'name' | 'configFiles' | 'workingDir'>;
  service?: string;
  tailLines: number;
  useSudo: boolean;
}): NonceStreamCommand {
  const safeTail = Math.max(20, Math.min(2000, Math.floor(Number(options.tailLines) || 100)));
  let serviceArg = '';
  if (options.service && options.service.trim()) {
    const svc = options.service.trim();
    if (!isValidComposeServiceName(svc)) {
      throw new Error('Nama service Docker Compose tidak valid.');
    }
    serviceArg = ` -- ${shellQuote(svc)}`;
  }
  const subArgs = `logs --no-color --tail ${safeTail} -f${serviceArg}`;
  const inner = buildComposeExecSnippet(
    options.stack.configFiles,
    options.stack.workingDir,
    options.stack.name,
    subArgs,
    false,
  );
  return buildNonceSudoStreamCommand(inner, options.useSudo);
}

/**
 * Builds a nonce-delimited read command for `compose.yaml` and `.env` so arbitrary text inside
 * files can never collide with markers, leading/trailing whitespace is preserved, and truncation is flagged.
 */
export function buildReadComposeFilesRequest(composePath: string, useSudo: boolean): ComposeReadRequest {
  const p = composePath.trim();
  if (!isValidComposeFilePath(p)) {
    throw new Error('Path file compose harus absolut dan berakhiran .yml atau .yaml.');
  }
  const nonce = createSafeNonce('read');
  const dir = getParentDir(p);
  const envPath = `${dir === '/' ? '' : dir}/.env`;
  const sudoVal = sudoValFor(useSudo);

  const command = [
    `SUDO=${shellQuote(sudoVal)}`,
    `_YSIZE=0; if $SUDO test -f ${shellQuote(p)}; then _YSIZE=$($SUDO wc -c ${shellQuote(p)} 2>/dev/null | awk '{print $1}'); fi`,
    `[ -z "$_YSIZE" ] && _YSIZE=0`,
    `_ESIZE=0; _EEX=0; if $SUDO test -f ${shellQuote(envPath)}; then _EEX=1; _ESIZE=$($SUDO wc -c ${shellQuote(envPath)} 2>/dev/null | awk '{print $1}'); fi`,
    `[ -z "$_ESIZE" ] && _ESIZE=0`,
    `printf '__META_%s__\\nenv_exists=%s\\nyaml_bytes=%s\\nenv_bytes=%s\\n' ${shellQuote(nonce)} "$_EEX" "$_YSIZE" "$_ESIZE"`,
    `printf '__YAML_%s__\\n' ${shellQuote(nonce)}`,
    `if $SUDO test -f ${shellQuote(p)}; then $SUDO head -c ${MAX_COMPOSE_YAML_BYTES} -- ${shellQuote(p)} | base64 | tr -d '\\r\\n'; fi`,
    `printf '\\n__ENDYAML_%s__\\n' ${shellQuote(nonce)}`,
    `printf '__ENV_%s__\\n' ${shellQuote(nonce)}`,
    `if [ "$_EEX" = "1" ]; then $SUDO head -c ${MAX_COMPOSE_ENV_BYTES} -- ${shellQuote(envPath)} | base64 | tr -d '\\r\\n'; fi`,
    `printf '\\n__ENDENV_%s__\\n' ${shellQuote(nonce)}`,
  ].join('\n');

  return { command, nonce };
}

export function buildReadComposeFilesCommand(composePath: string, useSudo: boolean): string {
  const p = composePath.trim();
  if (!isValidComposeFilePath(p)) {
    throw new Error('Path file compose harus absolut dan berakhiran .yml atau .yaml.');
  }
  const dir = getParentDir(p);
  const envPath = `${dir === '/' ? '' : dir}/.env`;
  const sudoVal = sudoValFor(useSudo);

  return [
    `SUDO=${shellQuote(sudoVal)}`,
    `echo ${shellQuote(COMPOSE_MARKER_YAML)}`,
    `if $SUDO test -f ${shellQuote(p)}; then $SUDO head -c ${MAX_COMPOSE_YAML_BYTES} -- ${shellQuote(p)}; fi`,
    `echo ""`,
    `echo ${shellQuote(COMPOSE_MARKER_ENV_EXISTS)}`,
    `if $SUDO test -f ${shellQuote(envPath)}; then echo "1"; else echo "0"; fi`,
    `echo ${shellQuote(COMPOSE_MARKER_ENV)}`,
    `if $SUDO test -f ${shellQuote(envPath)}; then $SUDO head -c ${MAX_COMPOSE_ENV_BYTES} -- ${shellQuote(envPath)}; fi`,
    `echo ""`,
  ].join('\n');
}

function buildChunkedStageCommands(
  stagePath: string,
  b64Payload: string,
  useSudo: boolean,
): string[] {
  const sudoVal = sudoValFor(useSudo);
  const chunks = splitBase64Chunks(b64Payload, B64_CHUNK_SIZE);
  const qStage = shellQuote(stagePath);
  const dir = getParentDir(stagePath);
  const qDir = shellQuote(dir);

  if (chunks.length === 0) {
    return [
      `set -e\numask 077\n${sudoVal}mkdir -p -- ${qDir}\n${sudoVal}sh -c ': > "$1"' _ ${qStage}\necho "STAGE_OK"`,
    ];
  }
  const cmds: string[] = [
    [
      'set -e',
      'umask 077',
      `${sudoVal}mkdir -p -- ${qDir}`,
      `if ${sudoVal}test -L ${qStage}; then echo "WRITE_FAILED:symlink_stage"; exit 1; fi`,
      `printf '%s' ${shellQuote(chunks[0]!)} | ${sudoVal}tee ${qStage} >/dev/null`,
      'echo "STAGE_OK"',
    ].join('\n'),
  ];
  for (let i = 1; i < chunks.length; i++) {
    cmds.push(
      `set -e\nprintf '%s' ${shellQuote(chunks[i]!)} | ${sudoVal}tee -a ${qStage} >/dev/null\necho "STAGE_OK"`,
    );
  }
  return cmds;
}

export function buildValidateComposeYamlCommand(options: {
  composePath: string;
  yamlContent: string;
  envContent?: string;
  saveEnv?: boolean;
  projectName?: string;
  useSudo: boolean;
}): string {
  return buildValidateComposeYamlCommands(options).join('\n');
}

export function buildValidateComposeYamlCommands(options: {
  composePath: string;
  yamlContent: string;
  envContent?: string;
  saveEnv?: boolean;
  projectName?: string;
  useSudo: boolean;
}): string[] {
  const p = options.composePath.trim();
  if (!isValidComposeFilePath(p)) {
    throw new Error('Path file compose tidak valid.');
  }
  const dir = getParentDir(p);
  const yamlB64 = encodeUtf8Base64(options.yamlContent);
  const envB64 = encodeUtf8Base64(options.envContent ?? '');
  const yamlChunks = splitBase64Chunks(yamlB64, B64_CHUNK_SIZE);
  const envChunks = options.saveEnv ? splitBase64Chunks(envB64, B64_CHUNK_SIZE) : [];
  const cleanProject = options.projectName?.trim() || '';
  const pFlag =
    cleanProject && isValidComposeProjectName(cleanProject)
      ? `-p ${shellQuote(cleanProject)} `
      : '';
  const useMultiCall = yamlChunks.length > 1 || envChunks.length > 1;
  const sudoVal = sudoValFor(options.useSudo);

  if (!useMultiCall) {
    return [
      [
        buildComposeProbePreamble(options.useSudo),
        'umask 077',
        `if ! command -v base64 >/dev/null 2>&1; then echo "base64 tidak ditemukan di server."; exit 1; fi`,
        `if [ "$_MODE" = "none" ]; then echo "Docker Compose tidak ditemukan."; exit 127; fi`,
        `_DIR=${shellQuote(dir)}`,
        `_REAL_DIR="$_DIR"`,
        `if ! $SUDO test -d "$_DIR"; then _REAL_DIR="/tmp"; fi`,
        `_TMP_YAML="$($SUDO mktemp "$_REAL_DIR/.boba-val.XXXXXX.yml" 2>/dev/null || $SUDO mktemp /tmp/.boba-val.XXXXXX.yml)"`,
        `_TMP_B64="$($SUDO mktemp /tmp/.boba-b64.XXXXXX)"`,
        `_TMP_ENV=""`,
        `_TMP_EB64=""`,
        `trap '$SUDO rm -f -- "$_TMP_YAML" "$_TMP_B64" "$_TMP_ENV" "$_TMP_EB64"' EXIT`,
        yamlChunks.length > 0
          ? `printf '%s' ${shellQuote(yamlChunks[0]!)} | $SUDO tee "$_TMP_B64" >/dev/null`
          : `$SUDO sh -c ': > "$1"' _ "$_TMP_B64"`,
        `if ! $SUDO sh -c 'base64 -d "$1" > "$2"' _ "$_TMP_B64" "$_TMP_YAML"; then echo "Gagal decode YAML base64."; exit 1; fi`,
        ...(options.saveEnv
          ? [
              `_TMP_ENV="$($SUDO mktemp "$_REAL_DIR/.boba-env.XXXXXX" 2>/dev/null || $SUDO mktemp /tmp/.boba-env.XXXXXX)"`,
              `_TMP_EB64="$($SUDO mktemp /tmp/.boba-eb64.XXXXXX)"`,
              envChunks.length > 0
                ? `printf '%s' ${shellQuote(envChunks[0]!)} | $SUDO tee "$_TMP_EB64" >/dev/null`
                : `$SUDO sh -c ': > "$1"' _ "$_TMP_EB64"`,
              `if ! $SUDO sh -c 'base64 -d "$1" > "$2"' _ "$_TMP_EB64" "$_TMP_ENV"; then echo "Gagal decode .env base64."; exit 1; fi`,
              `$SUDO chmod 600 -- "$_TMP_ENV"`,
            ]
          : []),
        `if [ "$_MODE" = "plugin_v2" ]; then`,
        options.saveEnv
          ? `  $SUDO"$_DOCKER" compose ${pFlag}--project-directory "$_REAL_DIR" --env-file "$_TMP_ENV" -f "$_TMP_YAML" config -q`
          : `  $SUDO"$_DOCKER" compose ${pFlag}--project-directory "$_REAL_DIR" -f "$_TMP_YAML" config -q`,
        `else`,
        options.saveEnv
          ? `  if $SUDO"$_COMP" --help 2>&1 | grep -q -- '--env-file'; then (cd "$_REAL_DIR" && $SUDO"$_COMP" ${pFlag}--env-file "$_TMP_ENV" -f "$_TMP_YAML" config -q); else (cd "$_REAL_DIR" && $SUDO"$_COMP" ${pFlag}-f "$_TMP_YAML" config -q); fi`
          : `  (cd "$_REAL_DIR" && $SUDO"$_COMP" ${pFlag}-f "$_TMP_YAML" config -q)`,
        `fi`,
        `echo "VALID_OK"`,
      ].join('\n'),
    ];
  }

  // Multi-call chunked staging for large YAML/.env payloads (> 48 KiB base64)
  const nonce = createSafeNonce('val');
  const stageYaml = `/tmp/.boba-vyaml-${nonce}.b64`;
  const stageEnv = `/tmp/.boba-venv-${nonce}.b64`;
  const cmds = [...buildChunkedStageCommands(stageYaml, yamlB64, options.useSudo)];
  if (options.saveEnv) {
    cmds.push(...buildChunkedStageCommands(stageEnv, envB64, options.useSudo));
  }
  cmds.push(
    [
      buildComposeProbePreamble(options.useSudo),
      'umask 077',
      `if [ "$_MODE" = "none" ]; then $SUDO rm -f -- ${shellQuote(stageYaml)} ${shellQuote(stageEnv)}; echo "Docker Compose tidak ditemukan."; exit 127; fi`,
      `_DIR=${shellQuote(dir)}`,
      `_REAL_DIR="$_DIR"`,
      `if ! $SUDO test -d "$_DIR"; then _REAL_DIR="/tmp"; fi`,
      `_TMP_YAML="$($SUDO mktemp "$_REAL_DIR/.boba-val.XXXXXX.yml" 2>/dev/null || $SUDO mktemp /tmp/.boba-val.XXXXXX.yml)"`,
      `_TMP_ENV=""`,
      `trap '$SUDO rm -f -- "$_TMP_YAML" "$_TMP_ENV" ${shellQuote(stageYaml)} ${shellQuote(stageEnv)}' EXIT`,
      `if ! ${sudoVal}sh -c 'base64 -d "$1" > "$2"' _ ${shellQuote(stageYaml)} "$_TMP_YAML"; then echo "Gagal decode YAML base64."; exit 1; fi`,
      ...(options.saveEnv
        ? [
            `_TMP_ENV="$($SUDO mktemp "$_REAL_DIR/.boba-env.XXXXXX" 2>/dev/null || $SUDO mktemp /tmp/.boba-env.XXXXXX)"`,
            `if ! ${sudoVal}sh -c 'base64 -d "$1" > "$2"' _ ${shellQuote(stageEnv)} "$_TMP_ENV"; then echo "Gagal decode .env base64."; exit 1; fi`,
            `$SUDO chmod 600 -- "$_TMP_ENV"`,
          ]
        : []),
      `if [ "$_MODE" = "plugin_v2" ]; then`,
      options.saveEnv
        ? `  $SUDO"$_DOCKER" compose ${pFlag}--project-directory "$_REAL_DIR" --env-file "$_TMP_ENV" -f "$_TMP_YAML" config -q`
        : `  $SUDO"$_DOCKER" compose ${pFlag}--project-directory "$_REAL_DIR" -f "$_TMP_YAML" config -q`,
      `else`,
      `  (cd "$_REAL_DIR" && $SUDO"$_COMP" ${pFlag}-f "$_TMP_YAML" config -q)`,
      `fi`,
      `echo "VALID_OK"`,
    ].join('\n'),
  );
  return cmds;
}

export function buildSaveComposeFilesCommand(options: {
  composePath: string;
  yamlContent: string;
  saveEnv: boolean;
  envContent?: string;
  projectName?: string;
  useSudo: boolean;
  upAfterSave?: boolean;
}): string {
  return buildSaveComposeFilesCommands(options).join('\n');
}

/**
 * Atomic, symlink-safe, `MAX_ARG_STRLEN`-safe save commands for `compose.yaml` + optional `.env`.
 * Creates target dir only after validation passes, preserves permissions on existing YAML,
 * locks `.env` and its backup to `0600`, and rolls back `compose.yaml` if moving `.env` fails.
 */
export function buildSaveComposeFilesCommands(options: {
  composePath: string;
  yamlContent: string;
  saveEnv: boolean;
  envContent?: string;
  projectName?: string;
  useSudo: boolean;
  upAfterSave?: boolean;
}): string[] {
  const p = options.composePath.trim();
  if (!isValidComposeFilePath(p)) {
    throw new Error('Path file compose harus absolut dan berakhiran .yml atau .yaml.');
  }
  if (!options.yamlContent.trim()) {
    throw new Error('Konten YAML tidak boleh kosong.');
  }
  const dir = getParentDir(p);
  const envPath = `${dir === '/' ? '' : dir}/.env`;
  const bakYaml = `${p}.boba.bak`;
  const bakEnv = `${envPath}.boba.bak`;
  const yamlB64 = encodeUtf8Base64(options.yamlContent);
  const envB64 = encodeUtf8Base64(options.envContent ?? '');
  const yamlChunks = splitBase64Chunks(yamlB64, B64_CHUNK_SIZE);
  const envChunks = options.saveEnv ? splitBase64Chunks(envB64, B64_CHUNK_SIZE) : [];
  const cleanProject = options.projectName?.trim() || '';
  const pFlag =
    cleanProject && isValidComposeProjectName(cleanProject)
      ? `-p ${shellQuote(cleanProject)} `
      : '';
  const useMultiCall = yamlChunks.length > 1 || envChunks.length > 1;
  const nonce = createSafeNonce('save');
  const stageYaml = `/tmp/.boba-syaml-${nonce}.b64`;
  const stageEnv = `/tmp/.boba-senv-${nonce}.b64`;
  const cmds: string[] = [];

  if (useMultiCall) {
    cmds.push(...buildChunkedStageCommands(stageYaml, yamlB64, options.useSudo));
    if (options.saveEnv) {
      cmds.push(...buildChunkedStageCommands(stageEnv, envB64, options.useSudo));
    }
  }

  const commitLines = [
    buildComposeProbePreamble(options.useSudo),
    'umask 077',
    `if ! command -v base64 >/dev/null 2>&1; then echo "base64 tidak ditemukan di server."; exit 1; fi`,
    `if [ "$_MODE" = "none" ]; then echo "Docker Compose tidak ditemukan di server."; exit 127; fi`,
    `_DIR=${shellQuote(dir)}`,
    `_FILE=${shellQuote(p)}`,
    `_BAK_YAML=${shellQuote(bakYaml)}`,
    `_ENV=${shellQuote(envPath)}`,
    `_BAK_ENV=${shellQuote(bakEnv)}`,
    `_VAL_DIR="$_DIR"`,
    `_DIR_EXISTS=1`,
    `if ! $SUDO test -d "$_DIR"; then _VAL_DIR="/tmp"; _DIR_EXISTS=0; fi`,
    `_TMP_YAML="$($SUDO mktemp "$_VAL_DIR/.boba-save.XXXXXX.yml" 2>/dev/null || $SUDO mktemp /tmp/.boba-save.XXXXXX.yml)"`,
    `_TMP_ENV=""`,
    `_B64_Y=${shellQuote(useMultiCall ? stageYaml : '')}`,
    `_B64_E=${shellQuote(useMultiCall ? stageEnv : '')}`,
    `trap '$SUDO rm -f -- "$_TMP_YAML" "$_TMP_ENV" "$_B64_Y" "$_B64_E"' EXIT`,
  ];

  if (!useMultiCall) {
    commitLines.push(
      `_B64_Y="$($SUDO mktemp /tmp/.boba-b64y.XXXXXX)"`,
      `printf '%s' ${shellQuote(yamlChunks[0]!)} | $SUDO tee "$_B64_Y" >/dev/null || exit 1`,
    );
  }
  commitLines.push(
    `if ! $SUDO sh -c 'base64 -d "$1" > "$2"' _ "$_B64_Y" "$_TMP_YAML"; then echo "Gagal decode YAML base64." >&2; exit 1; fi`,
  );

  if (options.saveEnv) {
    commitLines.push(`_TMP_ENV="$($SUDO mktemp "$_VAL_DIR/.boba-env.XXXXXX" 2>/dev/null || $SUDO mktemp /tmp/.boba-env.XXXXXX)"`);
    if (!useMultiCall) {
      commitLines.push(
        `_B64_E="$($SUDO mktemp /tmp/.boba-b64e.XXXXXX)"`,
        envChunks.length > 0
          ? `printf '%s' ${shellQuote(envChunks[0]!)} | $SUDO tee "$_B64_E" >/dev/null || exit 1`
          : `$SUDO sh -c ': > "$1"' _ "$_B64_E"`,
      );
    }
    commitLines.push(
      `if ! $SUDO sh -c 'base64 -d "$1" > "$2"' _ "$_B64_E" "$_TMP_ENV"; then echo "Gagal decode .env base64." >&2; exit 1; fi`,
      `$SUDO chmod 600 -- "$_TMP_ENV" || exit 1`,
    );
  }

  commitLines.push(
    `if [ "$_MODE" = "plugin_v2" ]; then`,
    options.saveEnv
      ? `  _VAL_OUT="$($SUDO"$_DOCKER" compose ${pFlag}--project-directory "$_VAL_DIR" --env-file "$_TMP_ENV" -f "$_TMP_YAML" config -q 2>&1)"`
      : `  _VAL_OUT="$($SUDO"$_DOCKER" compose ${pFlag}--project-directory "$_VAL_DIR" -f "$_TMP_YAML" config -q 2>&1)"`,
    `  _VAL_RC=$?`,
    `else`,
    options.saveEnv
      ? `  if $SUDO"$_COMP" --help 2>&1 | grep -q -- '--env-file'; then _VAL_OUT="$(cd "$_VAL_DIR" && $SUDO"$_COMP" ${pFlag}--env-file "$_TMP_ENV" -f "$_TMP_YAML" config -q 2>&1)"; else _VAL_OUT="$(cd "$_VAL_DIR" && $SUDO"$_COMP" ${pFlag}-f "$_TMP_YAML" config -q 2>&1)"; fi`
      : `  _VAL_OUT="$(cd "$_VAL_DIR" && $SUDO"$_COMP" ${pFlag}-f "$_TMP_YAML" config -q 2>&1)"`,
    `  _VAL_RC=$?`,
    `fi`,
    `if [ "$_VAL_RC" -ne 0 ]; then`,
    `  printf 'Validasi Compose gagal:\\n%s\\n' "$_VAL_OUT" >&2`,
    `  exit 1`,
    `fi`,
    // Create dir only after validation succeeds
    `if [ "$_DIR_EXISTS" = "0" ]; then $SUDO mkdir -p -- "$_DIR" || exit 1; fi`,
    // Move temp file inside target dir when validated in /tmp so mv stays atomic on same filesystem
    `_FINAL_TMP_Y="$($SUDO mktemp "$_DIR/.boba-fin.XXXXXX.yml")"`,
    `$SUDO cp -- "$_TMP_YAML" "$_FINAL_TMP_Y" || exit 1`,
    `if $SUDO test -f "$_FILE"; then`,
    `  $SUDO cp -p -- "$_FILE" "$_BAK_YAML" || true`,
    `  if $SUDO chmod --reference="$_FILE" "$_FINAL_TMP_Y" 2>/dev/null; then`,
    `    $SUDO chown --reference="$_FILE" "$_FINAL_TMP_Y" 2>/dev/null || true`,
    `  elif command -v stat >/dev/null 2>&1; then`,
    `    _P="$($SUDO stat -c '%a' "$_FILE" 2>/dev/null || true)"; [ -n "$_P" ] && $SUDO chmod "$_P" "$_FINAL_TMP_Y" || true`,
    `    _O="$($SUDO stat -c '%u:%g' "$_FILE" 2>/dev/null || true)"; [ -n "$_O" ] && $SUDO chown "$_O" "$_FINAL_TMP_Y" || true`,
    `  fi`,
    `else`,
    `  $SUDO chmod 644 -- "$_FINAL_TMP_Y" || true`,
    `fi`,
    `$SUDO mv -f -- "$_FINAL_TMP_Y" "$_FILE" || exit 1`,
  );

  if (options.saveEnv) {
    commitLines.push(
      `_FINAL_TMP_E="$($SUDO mktemp "$_DIR/.boba-fine.XXXXXX")"`,
      `if ! ($SUDO cp -- "$_TMP_ENV" "$_FINAL_TMP_E" && $SUDO chmod 600 -- "$_FINAL_TMP_E"); then`,
      `  $SUDO rm -f -- "$_FINAL_TMP_E"`,
      `  if $SUDO test -f "$_BAK_YAML"; then $SUDO mv -f -- "$_BAK_YAML" "$_FILE" || true; fi`,
      `  exit 1`,
      `fi`,
      `if $SUDO test -f "$_ENV"; then $SUDO cp -p -- "$_ENV" "$_BAK_ENV" && $SUDO chmod 600 -- "$_BAK_ENV" || true; fi`,
      `if ! $SUDO mv -f -- "$_FINAL_TMP_E" "$_ENV"; then`,
      `  $SUDO rm -f -- "$_FINAL_TMP_E"`,
      `  if $SUDO test -f "$_BAK_YAML"; then $SUDO mv -f -- "$_BAK_YAML" "$_FILE" || true; fi`,
      `  exit 1`,
      `fi`,
      `$SUDO chmod 600 -- "$_ENV" || true`,
    );
  }

  if (options.upAfterSave) {
    commitLines.push(
      `cd "$_DIR" || exit 1`,
      `if [ "$_MODE" = "plugin_v2" ]; then`,
      `  $SUDO"$_DOCKER" compose ${pFlag}--project-directory "$_DIR" -f "$_FILE" up -d --remove-orphans`,
      `else`,
      `  $SUDO"$_COMP" ${pFlag}-f "$_FILE" up -d --remove-orphans`,
      `fi`,
    );
  }

  commitLines.push(`echo "SAVE_OK"`);
  cmds.push(commitLines.join('\n'));
  return cmds;
}

export function buildImageUpdateCheckCommand(imageRef: string, useSudo: boolean): string {
  const ref = imageRef.trim();
  if (!isValidDockerRef(ref)) {
    throw new Error(`Referensi image tidak valid: ${ref}`);
  }
  const qRef = shellQuote(ref);
  return [
    buildComposeProbePreamble(useSudo),
    `echo ${shellQuote(COMPOSE_MARKER_IMG_CHECK)}`,
    `if [ -z "$_DOCKER" ]; then echo "STATUS=error"; echo "ERR=Docker tidak ditemukan"; exit 0; fi`,
    `_LOCAL="$($SUDO"$_DOCKER" image inspect --format '{{range .RepoDigests}}{{println .}}{{end}}' -- ${qRef} 2>/dev/null | grep -oE 'sha256:[0-9a-fA-F]{64}' | sort -u | tr '\\n' ',')"`,
    `if [ -z "$_LOCAL" ]; then echo "STATUS=local_only"; exit 0; fi`,
    `printf 'LOCAL=%s\\n' "$_LOCAL"`,
    `_TO=""`,
    `if command -v timeout >/dev/null 2>&1; then`,
    `  if timeout 1 true >/dev/null 2>&1; then _TO="timeout 15"; else _TO="timeout -t 15"; fi`,
    `fi`,
    `_ARCH="$(uname -m 2>/dev/null || echo amd64)"`,
    `case "$_ARCH" in x86_64) _ARCH="amd64" ;; aarch64|arm64) _ARCH="arm64" ;; armv7*) _ARCH="arm" ;; i386|i686) _ARCH="386" ;; esac`,
    `_REMOTE=""`,
    `_ERR=""`,
    // Prefer buildx imagetools inspect (returns multi-arch manifest list digest matching RepoDigests).
    // Do NOT fall back to manifest inspect on registry errors (avoids doubling rate-limited requests).
    `if $SUDO"$_DOCKER" buildx version >/dev/null 2>&1; then`,
    `  _OUT="$($_TO $SUDO"$_DOCKER" buildx imagetools inspect ${qRef} 2>&1)"`,
    `  _RC=$?`,
    `  if [ "$_RC" -eq 0 ]; then`,
    `    _REMOTE="$(printf '%s\\n' "$_OUT" | grep -E '^Digest:[[:space:]]*sha256:' | head -n 1 | grep -oE 'sha256:[0-9a-fA-F]{64}')"`,
    `  else`,
    `    _ERR="$(printf '%s' "$_OUT" | head -n 3 | tr '\\r\\n' '  ')"`,
    `  fi`,
    `else`,
    `  _OUT2="$($_TO $SUDO"$_DOCKER" manifest inspect --verbose ${qRef} 2>&1)"`,
    `  _RC2=$?`,
    `  if [ "$_RC2" -eq 0 ]; then`,
    `    printf 'ARCH=%s\\n' "$_ARCH"`,
    `    printf 'MANIFEST_JSON_START\\n%s\\nMANIFEST_JSON_END\\n' "$_OUT2"`,
    `    echo "STATUS=manifest"`,
    `    exit 0`,
    `  else`,
    `    _ERR="$(printf '%s' "$_OUT2" | head -n 3 | tr '\\r\\n' '  ')"`,
    `  fi`,
    `fi`,
    `if [ -n "$_REMOTE" ]; then`,
    `  printf 'REMOTE=%s\\n' "$_REMOTE"`,
    `  echo "STATUS=ok"`,
    `else`,
    `  echo "STATUS=error"`,
    `  printf 'ERR=%s\\n' "${'${_ERR:-Registry timeout / butuh login}'}"`,
    `fi`,
  ].join('\n');
}

export function buildInstallComposeCommand(useSudo: boolean): string {
  const sudoVal = sudoValFor(useSudo);
  return [
    `SUDO=${shellQuote(sudoVal)}`,
    `if command -v apt-get >/dev/null 2>&1; then`,
    `  $SUDO env DEBIAN_FRONTEND=noninteractive apt-get update -y && ($SUDO env DEBIAN_FRONTEND=noninteractive apt-get install -y docker-compose-plugin || $SUDO env DEBIAN_FRONTEND=noninteractive apt-get install -y docker-compose-v2)`,
    `elif command -v dnf >/dev/null 2>&1; then`,
    `  $SUDO dnf install -y docker-compose-plugin`,
    `elif command -v yum >/dev/null 2>&1; then`,
    `  $SUDO yum install -y docker-compose-plugin`,
    `elif command -v apk >/dev/null 2>&1; then`,
    `  $SUDO apk add --no-cache docker-cli-compose`,
    `elif command -v pacman >/dev/null 2>&1; then`,
    `  $SUDO pacman -S --noconfirm docker-compose`,
    `else`,
    `  echo "Package manager tidak dikenali. Silakan install docker-compose-plugin secara manual." >&2`,
    `  exit 1`,
    `fi`,
  ].join('\n');
}

// ==================== PARSERS ====================

function extractSection(raw: string, marker: string, nextMarkers: string[]): string {
  const idx = raw.indexOf(marker);
  if (idx === -1) return '';
  const start = idx + marker.length;
  let end = raw.length;
  for (const next of nextMarkers) {
    const nIdx = raw.indexOf(next, start);
    if (nIdx !== -1 && nIdx < end) {
      end = nIdx;
    }
  }
  return raw.slice(start, end).replace(/^\r?\n/, '').trim();
}

function decodeBase64Utf8(b64: string): string {
  const clean = b64.replace(/\s+/g, '');
  if (!clean) return '';
  if (typeof Buffer !== 'undefined') {
    return Buffer.from(clean, 'base64').toString('utf8');
  }
  const binary = atob(clean);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) {
    bytes[i] = binary.charCodeAt(i);
  }
  return new TextDecoder().decode(bytes);
}

function parseJsonArrayOrLines(text: string): any[] {
  const trimmed = text.trim();
  if (!trimmed) return [];
  if (trimmed.startsWith('[')) {
    try {
      const arr = JSON.parse(trimmed);
      return Array.isArray(arr) ? arr : [];
    } catch {
      // fall through to JSONL
    }
  }
  const items: any[] = [];
  for (const line of trimmed.split(/\r?\n/)) {
    const t = line.trim();
    if (!t || !t.startsWith('{')) continue;
    try {
      items.push(JSON.parse(t));
    } catch {
      // skip malformed line
    }
  }
  return items;
}

function parseRunningCountsFromStatus(status: string): { running: number; total: number } {
  if (!status) return { running: 0, total: 0 };
  let running = 0;
  let total = 0;
  const re = /([a-zA-Z]+)\((\d+)\)/g;
  let m: RegExpExecArray | null;
  while ((m = re.exec(status)) !== null) {
    const state = m[1]!.toLowerCase();
    const count = parseInt(m[2]!, 10) || 0;
    total += count;
    if (state === 'running') running += count;
  }
  return { running, total };
}

function formatPublishers(publishers: any): string {
  if (!Array.isArray(publishers) || publishers.length === 0) return '';
  const parts: string[] = [];
  for (const pub of publishers) {
    const rawUrl = String(pub?.URL || '');
    const url = rawUrl.includes(':') && !rawUrl.startsWith('[') ? `[${rawUrl}]` : rawUrl;
    const published = pub?.PublishedPort;
    const target = pub?.TargetPort;
    const proto = pub?.Protocol || 'tcp';
    if (published && target) {
      parts.push(`${url ? `${url}:` : ''}${published}->${target}/${proto}`);
    } else if (target) {
      parts.push(`${target}/${proto}`);
    }
  }
  return parts.join(', ');
}

export function parseComposeStacks(raw: string): DockerComposeStatus {
  const metaText = extractSection(raw, COMPOSE_MARKER_META, [
    COMPOSE_MARKER_LS,
    COMPOSE_MARKER_LABELS,
    COMPOSE_MARKER_DISK,
  ]);
  const lsText = extractSection(raw, COMPOSE_MARKER_LS, [
    COMPOSE_MARKER_LABELS,
    COMPOSE_MARKER_DISK,
  ]);
  const labelsText = extractSection(raw, COMPOSE_MARKER_LABELS, [COMPOSE_MARKER_DISK]);
  const diskText = extractSection(raw, COMPOSE_MARKER_DISK, []);

  let dockerBin = '';
  let composeMode: ComposeBinaryMode = 'none';
  let composeVersion = '';
  let pkgManager: DockerComposeStatus['pkgManager'] = 'unknown';
  let sudoRequired = false;
  let permissionDenied = false;

  for (const line of metaText.split(/\r?\n/)) {
    const eqIdx = line.indexOf('=');
    if (eqIdx <= 0) continue;
    const key = line.slice(0, eqIdx).trim();
    const val = line.slice(eqIdx + 1).trim();
    if (key === 'docker_bin') dockerBin = val;
    else if (key === 'mode' && (val === 'plugin_v2' || val === 'standalone_v1' || val === 'none')) {
      composeMode = val;
    } else if (key === 'version') composeVersion = val;
    else if (
      key === 'pkg_mgr' &&
      (val === 'apt' || val === 'dnf' || val === 'yum' || val === 'apk' || val === 'pacman')
    ) {
      pkgManager = val;
    } else if (key === 'sudo_required') sudoRequired = val === '1';
    else if (key === 'permission_denied') permissionDenied = val === '1';
  }

  const stacksMap = new Map<string, DockerComposeStack>();
  const runtimeKey = (name: string, workingDir: string): string =>
    `proj:${name.toLowerCase()}::dir:${workingDir.replace(/\/+$/, '')}`;

  // 1. Primary runtime source: docker compose ls -a --format json
  const lsItems = parseJsonArrayOrLines(lsText);
  for (const item of lsItems) {
    const name = String(item?.Name ?? item?.name ?? '').trim();
    if (!name) continue;
    const status = String(item?.Status ?? item?.status ?? 'unknown').trim();
    const rawFiles = String(item?.ConfigFiles ?? item?.configFiles ?? '').trim();
    const configFiles = rawFiles
      .split(',')
      .map((s) => s.trim())
      .filter((s) => isValidComposeFilePath(s));
    const workingDir = configFiles[0] ? getParentDir(configFiles[0]) : '';
    const counts = parseRunningCountsFromStatus(status);
    stacksMap.set(runtimeKey(name, workingDir), {
      name,
      status,
      runningCount: counts.running,
      totalCount: counts.total,
      configFiles,
      workingDir,
      source: 'runtime',
    });
  }

  // 2. Fallback / enrichment from docker ps -a labels (covers Compose v1, older v2, relative config_files)
  if (labelsText) {
    interface LabelAgg {
      name: string;
      workingDir: string;
      configFiles: Set<string>;
      stateCounts: Map<string, number>;
      running: number;
      total: number;
    }
    const labelMap = new Map<string, LabelAgg>();

    for (const line of labelsText.split(/\r?\n/)) {
      if (!line.trim()) continue;
      const parts = line.split('\t');
      if (parts.length < 3) continue;
      const state = (parts[1] ?? '').trim().toLowerCase() || 'unknown';
      const project = (parts[2] ?? '').trim();
      if (!project) continue;
      const workingDir = (parts[3] ?? '').trim().replace(/\/+$/, '');
      const rawCf = (parts[4] ?? '').trim();
      const k = runtimeKey(project, workingDir);
      let agg = labelMap.get(k);
      if (!agg) {
        agg = {
          name: project,
          workingDir,
          configFiles: new Set(),
          stateCounts: new Map(),
          running: 0,
          total: 0,
        };
        labelMap.set(k, agg);
      }
      agg.total += 1;
      if (state === 'running') agg.running += 1;
      agg.stateCounts.set(state, (agg.stateCounts.get(state) ?? 0) + 1);
      if (rawCf) {
        for (const f of rawCf.split(',')) {
          const resolved = resolveRelativeComposePath(f, workingDir);
          if (isValidComposeFilePath(resolved)) agg.configFiles.add(resolved);
        }
      }
    }

    for (const [k, agg] of labelMap.entries()) {
      const existing = stacksMap.get(k);
      const statusSummary = Array.from(agg.stateCounts.entries())
        .map(([st, cnt]) => `${st}(${cnt})`)
        .join(', ');
      if (!existing) {
        stacksMap.set(k, {
          name: agg.name,
          status: statusSummary,
          runningCount: agg.running,
          totalCount: agg.total,
          configFiles: Array.from(agg.configFiles),
          workingDir: agg.workingDir,
          source: 'runtime',
        });
      } else {
        if (existing.totalCount === 0 && agg.total > 0) {
          existing.totalCount = agg.total;
          existing.runningCount = agg.running;
          existing.status = statusSummary || existing.status;
        }
        if (existing.configFiles.length === 0 && agg.configFiles.size > 0) {
          existing.configFiles = Array.from(agg.configFiles);
        }
        if (!existing.workingDir && agg.workingDir) {
          existing.workingDir = agg.workingDir;
        }
      }
    }
  }

  // 3. Disk scan deduplication (matches runtime stack if same workingDir OR same config file)
  if (diskText) {
    const seenFiles = new Set<string>();
    const filesByDir = new Map<string, string[]>();
    for (const line of diskText.split(/\r?\n/)) {
      const f = line.trim();
      if (!isValidComposeFilePath(f) || seenFiles.has(f)) continue;
      seenFiles.add(f);
      const dir = getParentDir(f).replace(/\/+$/, '');
      const list = filesByDir.get(dir) ?? [];
      list.push(f);
      filesByDir.set(dir, list);
    }

    for (const [dir, files] of filesByDir.entries()) {
      const matched = Array.from(stacksMap.values()).filter(
        (st) =>
          st.workingDir.replace(/\/+$/, '') === dir ||
          st.configFiles.some((cf) => files.includes(cf)),
      );

      if (matched.length > 0) {
        for (const st of matched) {
          st.source = 'both';
          if (st.configFiles.length === 0) st.configFiles = [files[0]!];
        }
      } else {
        const sorted = [...files].sort((a, b) => {
          const score = (x: string) => {
            const base = getBaseName(x).toLowerCase();
            if (base === 'compose.yaml') return 0;
            if (base === 'compose.yml') return 1;
            if (base === 'docker-compose.yaml') return 2;
            return 3;
          };
          return score(a) - score(b);
        });
        const name = normalizeProjectName(getBaseName(dir));
        stacksMap.set(runtimeKey(name, dir), {
          name,
          status: 'not_started',
          runningCount: 0,
          totalCount: 0,
          configFiles: [sorted[0]!],
          workingDir: dir,
          source: 'disk',
        });
      }
    }
  }

  const stacks = Array.from(stacksMap.values()).sort((a, b) => {
    if (a.runningCount > 0 && b.runningCount === 0) return -1;
    if (a.runningCount === 0 && b.runningCount > 0) return 1;
    return a.name.localeCompare(b.name);
  });

  return {
    dockerBin,
    composeMode,
    composeVersion,
    pkgManager,
    sudoRequired,
    permissionDenied,
    stacks,
  };
}

export function parseComposeServices(raw: string): DockerComposeServiceStatus[] {
  const jsonText = extractSection(raw, COMPOSE_MARKER_SERVICES_JSON, [COMPOSE_MARKER_SERVICES_TSV]);
  const tsvText = extractSection(raw, COMPOSE_MARKER_SERVICES_TSV, []);

  const items = parseJsonArrayOrLines(jsonText);
  if (items.length > 0) {
    return items.map((item) => {
      const portsStr = String(item?.Ports ?? item?.ports ?? '').trim() || formatPublishers(item?.Publishers);
      const health = String(item?.Health ?? item?.health ?? '').trim();
      return {
        service: String(item?.Service ?? item?.service ?? '').trim() || '-',
        containerName: String(item?.Name ?? item?.Names ?? item?.name ?? '').trim() || '-',
        image: String(item?.Image ?? item?.image ?? '').trim() || '-',
        state: String(item?.State ?? item?.state ?? 'unknown').trim().toLowerCase(),
        status: String(item?.Status ?? item?.status ?? '').trim(),
        ports: portsStr,
        health: health || undefined,
      };
    });
  }

  if (!tsvText) return [];
  const results: DockerComposeServiceStatus[] = [];
  for (const line of tsvText.split(/\r?\n/)) {
    if (!line.trim()) continue;
    const parts = line.split('\t');
    if (parts.length < 4) continue;
    results.push({
      service: (parts[0] ?? '').trim() || '-',
      containerName: (parts[1] ?? '').trim() || '-',
      image: (parts[2] ?? '').trim() || '-',
      state: (parts[3] ?? '').trim().toLowerCase() || 'unknown',
      status: (parts[4] ?? '').trim(),
      ports: (parts[5] ?? '').trim(),
    });
  }
  return results;
}

export function parseReadComposeFiles(raw: string, nonce?: string): ReadComposeFilesResult {
  if (nonce) {
    const metaStart = `__META_${nonce}__`;
    const yamlStart = `__YAML_${nonce}__`;
    const yamlEnd = `__ENDYAML_${nonce}__`;
    const envStart = `__ENV_${nonce}__`;
    const envEnd = `__ENDENV_${nonce}__`;

    const metaBlock = extractSection(raw, metaStart, [yamlStart]);
    let envExists = false;
    let yamlBytes = 0;
    let envBytes = 0;
    for (const line of metaBlock.split(/\r?\n/)) {
      const eq = line.indexOf('=');
      if (eq <= 0) continue;
      const k = line.slice(0, eq).trim();
      const v = line.slice(eq + 1).trim();
      if (k === 'env_exists') envExists = v === '1';
      else if (k === 'yaml_bytes') yamlBytes = Number(v) || 0;
      else if (k === 'env_bytes') envBytes = Number(v) || 0;
    }

    const extractRawBetween = (sMarker: string, eMarker: string): string => {
      const s = raw.indexOf(sMarker);
      if (s === -1) return '';
      const start = s + sMarker.length;
      const e = raw.indexOf(eMarker, start);
      if (e === -1) return '';
      return raw.slice(start, e).replace(/\r?\n/g, '');
    };

    const yamlB64 = extractRawBetween(yamlStart, yamlEnd);
    const envB64 = extractRawBetween(envStart, envEnd);
    return {
      yaml: decodeBase64Utf8(yamlB64),
      env: decodeBase64Utf8(envB64),
      envExists,
      yamlTruncated: yamlBytes > MAX_COMPOSE_YAML_BYTES,
      envTruncated: envBytes > MAX_COMPOSE_ENV_BYTES,
    };
  }

  // Legacy marker fallback (preserves content without aggressive trimming)
  const extractLegacy = (marker: string, nextMarkers: string[]): string => {
    const idx = raw.indexOf(marker);
    if (idx === -1) return '';
    let start = idx + marker.length;
    if (raw[start] === '\r') start++;
    if (raw[start] === '\n') start++;
    let end = raw.length;
    for (const next of nextMarkers) {
      const nIdx = raw.indexOf(next, start);
      if (nIdx !== -1 && nIdx < end) end = nIdx;
    }
    let slice = raw.slice(start, end);
    if (slice.endsWith('\n')) slice = slice.slice(0, -1);
    if (slice.endsWith('\r')) slice = slice.slice(0, -1);
    return slice;
  };

  const yaml = extractLegacy(COMPOSE_MARKER_YAML, [COMPOSE_MARKER_ENV_EXISTS, COMPOSE_MARKER_ENV]);
  const envExistsRaw = extractSection(raw, COMPOSE_MARKER_ENV_EXISTS, [COMPOSE_MARKER_ENV]);
  const env = extractLegacy(COMPOSE_MARKER_ENV, []);
  return {
    yaml,
    env,
    envExists: envExistsRaw.trim() === '1',
    yamlTruncated: false,
    envTruncated: false,
  };
}

function selectDigestFromManifestVerbose(manifestJson: string, arch: string): string {
  try {
    const parsed = JSON.parse(manifestJson);
    if (Array.isArray(parsed)) {
      const exact = parsed.find(
        (entry) =>
          entry?.Descriptor?.platform?.os === 'linux' &&
          entry?.Descriptor?.platform?.architecture === arch &&
          typeof entry?.Descriptor?.digest === 'string',
      );
      if (exact) return String(exact.Descriptor.digest).toLowerCase();
      const anyLinux = parsed.find(
        (entry) =>
          entry?.Descriptor?.platform?.os === 'linux' &&
          typeof entry?.Descriptor?.digest === 'string',
      );
      if (anyLinux) return String(anyLinux.Descriptor.digest).toLowerCase();
    } else if (parsed && typeof parsed?.Descriptor?.digest === 'string') {
      return String(parsed.Descriptor.digest).toLowerCase();
    }
  } catch {
    // ignore malformed manifest JSON
  }
  return '';
}

export function parseImageUpdateResult(imageRef: string, raw: string): ComposeImageCheckResult {
  const section = extractSection(raw, COMPOSE_MARKER_IMG_CHECK, []) || raw;
  let statusRaw = '';
  let localRaw = '';
  let remoteDigest = '';
  let errorMsg = '';
  let arch = 'amd64';

  for (const line of section.split(/\r?\n/)) {
    const trimmed = line.trim();
    if (trimmed.startsWith('STATUS=')) statusRaw = trimmed.slice(7).trim();
    else if (trimmed.startsWith('LOCAL=')) localRaw = trimmed.slice(6).trim();
    else if (trimmed.startsWith('REMOTE=')) remoteDigest = trimmed.slice(7).trim().toLowerCase();
    else if (trimmed.startsWith('ERR=')) errorMsg = trimmed.slice(4).trim();
    else if (trimmed.startsWith('ARCH=')) arch = trimmed.slice(5).trim() || 'amd64';
  }

  if (statusRaw === 'local_only') {
    return { image: imageRef, status: 'local_only' };
  }

  const localDigests = localRaw
    .split(',')
    .map((s) => s.trim().toLowerCase())
    .filter((s) => /^sha256:[0-9a-f]{64}$/.test(s));

  if (statusRaw === 'manifest') {
    const mStart = section.indexOf('MANIFEST_JSON_START');
    const mEnd = section.indexOf('MANIFEST_JSON_END');
    if (mStart !== -1 && mEnd > mStart) {
      const mJson = section.slice(mStart + 'MANIFEST_JSON_START'.length, mEnd).trim();
      remoteDigest = selectDigestFromManifestVerbose(mJson, arch);
    }
  }

  if (statusRaw === 'error' || !remoteDigest) {
    return {
      image: imageRef,
      localDigest: localDigests[0],
      status: 'error',
      error: errorMsg || 'Gagal memeriksa digest registry',
    };
  }

  if (localDigests.length === 0) {
    return {
      image: imageRef,
      remoteDigest,
      status: 'local_only',
    };
  }

  const isUpToDate = localDigests.includes(remoteDigest);
  return {
    image: imageRef,
    localDigest: localDigests[0],
    remoteDigest,
    status: isUpToDate ? 'up_to_date' : 'update_available',
  };
}
