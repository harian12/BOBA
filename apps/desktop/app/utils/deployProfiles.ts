import {
  shellQuote,
  isValidRemoteAbsPath,
  isValidHttpUrl,
  createSafeNonce,
  encodeUtf8Base64,
  splitBase64Chunks,
} from './shellSafe.ts';
import type { AppInfo } from './appsParser.ts';

export type DeployStackPreset =
  | 'laravel'
  | 'nextjs'
  | 'nuxt'
  | 'node'
  | 'django'
  | 'docker_compose'
  | 'custom';

export interface DeployStep {
  id: string;
  label: string;
  command: string;
  enabled: boolean;
  continue_on_error?: boolean;
  use_sudo?: boolean;
}

export interface DeployProfile {
  id: string;
  session_id: string;
  name: string;
  preset: DeployStackPreset;
  app_path: string;
  branch: string;
  lock_timeout_sec?: number;
  use_flock?: boolean;
  health_check_url?: string;
  health_check_expect_status?: number;
  steps: DeployStep[];
  created_at: string;
  updated_at: string;
}

export interface DeployPreflightResult {
  exists: boolean;
  isGitRepo: boolean;
  dubiousOwnership: boolean;
  currentBranch: string;
  currentCommit: string;
  currentCommitShort: string;
  currentCommitSubject: string;
  isDirty: boolean;
  dirtyFiles: string[];
  diskAvailHuman: string;
  diskUsedPercent: number;
  behindCount: number | null;
  warnings: string[];
}

export interface DeployHistoryItem {
  id: string;
  profileId: string;
  action: 'deploy' | 'rollback';
  prevCommit: string;
  newCommit: string;
  status: 'success' | 'failed' | 'cancelled';
  startedAt: string;
  finishedAt: string;
  durationSec: number;
  healthStatus?: number;
  failedStep?: string;
  logTail: string;
}

export interface DeployPresetDef {
  id: DeployStackPreset;
  label: string;
  description: string;
  defaultSteps: Omit<DeployStep, 'id'>[];
}

export const DEPLOY_PRESETS: DeployPresetDef[] = [
  {
    id: 'laravel',
    label: 'Laravel (PHP)',
    description: 'Maintenance mode aman (auto-up), git pull, composer install, migrate, optimize, reload queue.',
    defaultSteps: [
      { label: 'Maintenance Mode (down)', command: 'php artisan down --retry=60 || true', enabled: false },
      { label: 'Git Pull', command: 'git pull --ff-only origin "$BOBA_BRANCH"', enabled: true },
      { label: 'Composer Install', command: 'composer install --no-dev --optimize-autoloader --no-interaction', enabled: true },
      { label: 'Database Migrate', command: 'php artisan migrate --force', enabled: true },
      { label: 'Optimize & Cache', command: 'php artisan optimize:clear && php artisan optimize', enabled: true },
      { label: 'Restart Queue', command: 'php artisan queue:restart || true', enabled: true },
      { label: 'Exit Maintenance (up)', command: 'php artisan up', enabled: false },
    ],
  },
  {
    id: 'nextjs',
    label: 'Next.js (Node / Bun)',
    description: 'Git pull, install dependencies, build produksi, reload PM2/systemd.',
    defaultSteps: [
      { label: 'Git Pull', command: 'git pull --ff-only origin "$BOBA_BRANCH"', enabled: true },
      { label: 'Install Dependencies', command: 'if [ -f bun.lockb ] || [ -f bun.lock ]; then bun install --frozen-lockfile; elif [ -f pnpm-lock.yaml ]; then pnpm install --frozen-lockfile; else npm ci; fi', enabled: true },
      { label: 'Build Produksi', command: 'if [ -f bun.lockb ] || [ -f bun.lock ]; then bun run build; else npm run build; fi', enabled: true },
      { label: 'Reload PM2', command: 'pm2 reload all || pm2 restart all', enabled: true },
    ],
  },
  {
    id: 'nuxt',
    label: 'Nuxt (Node / Bun)',
    description: 'Git pull, install dependencies, nuxt build, reload PM2.',
    defaultSteps: [
      { label: 'Git Pull', command: 'git pull --ff-only origin "$BOBA_BRANCH"', enabled: true },
      { label: 'Install Dependencies', command: 'if [ -f bun.lockb ] || [ -f bun.lock ]; then bun install --frozen-lockfile; elif [ -f pnpm-lock.yaml ]; then pnpm install --frozen-lockfile; else npm ci; fi', enabled: true },
      { label: 'Nuxt Build', command: 'if [ -f bun.lockb ] || [ -f bun.lock ]; then bun run build; else npm run build; fi', enabled: true },
      { label: 'Reload PM2', command: 'pm2 reload all || pm2 restart all', enabled: true },
    ],
  },
  {
    id: 'node',
    label: 'Node.js / Bun API',
    description: 'Git pull, install dependencies, build opsional, restart PM2.',
    defaultSteps: [
      { label: 'Git Pull', command: 'git pull --ff-only origin "$BOBA_BRANCH"', enabled: true },
      { label: 'Install Dependencies', command: 'if [ -f bun.lockb ] || [ -f bun.lock ]; then bun install --frozen-lockfile; else npm ci --omit=dev; fi', enabled: true },
      { label: 'Restart PM2', command: 'pm2 reload all || pm2 restart all', enabled: true },
    ],
  },
  {
    id: 'django',
    label: 'Django (Python)',
    description: 'Git pull, pip install via venv, migrate, collectstatic, restart gunicorn.',
    defaultSteps: [
      { label: 'Git Pull', command: 'git pull --ff-only origin "$BOBA_BRANCH"', enabled: true },
      { label: 'Pip Install (venv)', command: 'if [ -d .venv ]; then .venv/bin/pip install -r requirements.txt; elif [ -d venv ]; then venv/bin/pip install -r requirements.txt; else pip3 install -r requirements.txt; fi', enabled: true },
      { label: 'Django Migrate', command: 'if [ -d .venv ]; then .venv/bin/python manage.py migrate --noinput; else python3 manage.py migrate --noinput; fi', enabled: true },
      { label: 'Collectstatic', command: 'if [ -d .venv ]; then .venv/bin/python manage.py collectstatic --noinput; else python3 manage.py collectstatic --noinput; fi', enabled: true },
      { label: 'Restart Gunicorn', command: 'sudo -n systemctl restart gunicorn || true', enabled: true },
    ],
  },
  {
    id: 'docker_compose',
    label: 'Docker Compose',
    description: 'Git pull, docker compose build/pull, up -d tanpa orphan.',
    defaultSteps: [
      { label: 'Git Pull', command: 'git pull --ff-only origin "$BOBA_BRANCH"', enabled: true },
      { label: 'Pull Images', command: 'docker compose pull || true', enabled: true },
      { label: 'Build & Up (-d)', command: 'docker compose up -d --build --remove-orphans', enabled: true },
    ],
  },
  {
    id: 'custom',
    label: 'Custom Pipeline',
    description: 'Susun sendiri urutan perintah deploy Anda.',
    defaultSteps: [
      { label: 'Git Pull', command: 'git pull --ff-only origin "$BOBA_BRANCH"', enabled: true },
    ],
  },
];

export function createStepsForPreset(preset: DeployStackPreset): DeployStep[] {
  const found = DEPLOY_PRESETS.find((p) => p.id === preset) || DEPLOY_PRESETS[DEPLOY_PRESETS.length - 1]!;
  return found.defaultSteps.map((st, idx) => ({
    id: `st_${preset}_${idx + 1}`,
    label: st.label,
    command: st.command,
    enabled: st.enabled,
    continue_on_error: st.continue_on_error,
    use_sudo: st.use_sudo,
  }));
}

export function isValidGitBranch(branch: string): boolean {
  if (!branch || branch !== branch.trim() || /[\r\n\0\s]/.test(branch)) return false;
  if (branch.startsWith('-') || branch.includes('..') || branch.includes('@{') || branch.endsWith('.lock') || branch.endsWith('/')) {
    return false;
  }
  return /^[a-zA-Z0-9][a-zA-Z0-9._\/-]{0,127}$/.test(branch);
}

export function isValidCommitSha(sha: string): boolean {
  if (!sha || sha !== sha.trim()) return false;
  return /^[0-9a-f]{7,40}$/i.test(sha);
}

export function validateDeployProfile(profile: DeployProfile): string[] {
  const errs: string[] = [];
  if (!profile.name.trim()) errs.push('Nama profil wajib diisi.');
  if (!isValidRemoteAbsPath(profile.app_path)) errs.push('Path aplikasi harus path absolut POSIX yang valid.');
  if (!isValidGitBranch(profile.branch)) errs.push('Nama branch Git tidak valid.');
  if (profile.health_check_url && !isValidHttpUrl(profile.health_check_url)) {
    errs.push('URL Health Check harus http:// atau https://.');
  }
  if (!profile.steps.some((s) => s.enabled && s.command.trim())) {
    errs.push('Aktifkan minimal 1 step deploy dengan perintah yang tidak kosong.');
  }
  return errs;
}

const RISKY_STEP_PATTERNS: Array<{ re: RegExp; reason: string }> = [
  { re: /\brm\s+-[a-zA-Z]*r[a-zA-Z]*f\b/i, reason: 'Mengandung rm -rf' },
  { re: /\bcurl\b[^|\n]*\|\s*(sh|bash)\b|\bwget\b[^|\n]*\|\s*(sh|bash)\b/i, reason: 'Mengunduh & menjalankan script langsung (curl/wget | sh)' },
  { re: /\bchmod\s+(-R\s+)?777\b/i, reason: 'Mengubah permission ke 777' },
  { re: /\bDROP\s+(DATABASE|TABLE)\b/i, reason: 'Menghapus database/tabel' },
];

export function assessDeployCommandRisks(steps: DeployStep[]): string[] {
  const hits: string[] = [];
  for (const st of steps) {
    if (!st.enabled) continue;
    for (const p of RISKY_STEP_PATTERNS) {
      if (p.re.test(st.command)) {
        hits.push(`${st.label}: ${p.reason}`);
      }
    }
  }
  return hits;
}

export function suggestProfilesFromApps(apps: AppInfo[], sessionId: string): DeployProfile[] {
  const now = new Date().toISOString();
  const seenPaths = new Set<string>();
  const suggestions: DeployProfile[] = [];

  for (const app of apps) {
    const rawPath = app.path || (app.kind === 'pm2' && app.detail.startsWith('/') ? app.detail.replace(/\/[^/]+$/, '') : '');
    if (!rawPath || !isValidRemoteAbsPath(rawPath) || seenPaths.has(rawPath)) continue;
    seenPaths.add(rawPath);

    const detail = `${app.name} ${app.detail}`.toLowerCase();
    let preset: DeployStackPreset = 'custom';
    if (detail.includes('laravel') || detail.includes('artisan')) preset = 'laravel';
    else if (detail.includes('next')) preset = 'nextjs';
    else if (detail.includes('nuxt')) preset = 'nuxt';
    else if (detail.includes('django') || detail.includes('gunicorn')) preset = 'django';
    else if (app.kind === 'docker') preset = 'docker_compose';
    else if (app.kind === 'pm2' || detail.includes('node')) preset = 'node';

    suggestions.push({
      id: `dp_${Date.now().toString(36)}_${suggestions.length + 1}`,
      session_id: sessionId,
      name: app.name || rawPath.split('/').pop() || 'App',
      preset,
      app_path: rawPath,
      branch: 'main',
      use_flock: true,
      lock_timeout_sec: 900,
      health_check_expect_status: 200,
      steps: createStepsForPreset(preset),
      created_at: now,
      updated_at: now,
    });
  }
  return suggestions;
}

export function buildPreflightCommand(profile: DeployProfile, useSudo = false, fetchRemote = false): string {
  if (!isValidRemoteAbsPath(profile.app_path)) throw new Error('Path aplikasi tidak valid.');
  const s = useSudo ? 'sudo -n ' : '';
  const qPath = shellQuote(profile.app_path);
  const nonce = createSafeNonce('dpf');
  const end = `__END_${nonce}__`;
  return [
    'export LC_ALL=C',
    `echo "---NONCE:${nonce}---"`,
    `if ${s}test -d ${qPath}; then echo "EXISTS=1"; else echo "EXISTS=0"; exit 0; fi`,
    `echo "---DISK_${nonce}---"`,
    `(df -P -h ${qPath} 2>/dev/null || df -h ${qPath} 2>/dev/null) | awk 'NR==2{print $4" "$5}'`,
    `echo "${end}"`,
    `echo "---GIT_${nonce}---"`,
    `_gout="$(${s}sh -c 'cd "$1" && git rev-parse --is-inside-work-tree 2>&1' _ ${qPath})" || true`,
    `echo "GIT_CHECK=$_gout"`,
    `if [ "$_gout" = "true" ]; then`,
    fetchRemote ? `  ${s}sh -c 'cd "$1" && git fetch --quiet origin 2>/dev/null || true' _ ${qPath}` : '  :',
    `  echo "BRANCH=$(${s}sh -c 'cd "$1" && git rev-parse --abbrev-ref HEAD 2>/dev/null' _ ${qPath})"`,
    `  echo "COMMIT=$(${s}sh -c 'cd "$1" && git rev-parse HEAD 2>/dev/null' _ ${qPath})"`,
    `  echo "SHORT=$(${s}sh -c 'cd "$1" && git rev-parse --short HEAD 2>/dev/null' _ ${qPath})"`,
    `  echo "SUBJECT=$(${s}sh -c 'cd "$1" && git log -1 --pretty=%s 2>/dev/null' _ ${qPath})"`,
    `  echo "BEHIND=$(${s}sh -c 'cd "$1" && git rev-list --count HEAD..@{u} 2>/dev/null || echo ""' _ ${qPath})"`,
    `  echo "---DIRTY_${nonce}---"`,
    `  ${s}sh -c 'cd "$1" && git status --porcelain 2>/dev/null | head -n 40' _ ${qPath}`,
    `  echo "${end}"`,
    `fi`,
  ].join('\n');
}

export function parsePreflightOutput(raw: string): DeployPreflightResult {
  const result: DeployPreflightResult = {
    exists: raw.includes('EXISTS=1'),
    isGitRepo: false,
    dubiousOwnership: /dubious ownership/i.test(raw),
    currentBranch: '',
    currentCommit: '',
    currentCommitShort: '',
    currentCommitSubject: '',
    isDirty: false,
    dirtyFiles: [],
    diskAvailHuman: '-',
    diskUsedPercent: 0,
    behindCount: null,
    warnings: [],
  };
  if (!result.exists) {
    result.warnings.push('Direktori aplikasi tidak ditemukan di server.');
    return result;
  }

  const nonce = raw.match(/---NONCE:([a-zA-Z0-9_]+)---/)?.[1] || '';
  const extract = (name: string) => {
    if (!nonce) return '';
    const start = raw.indexOf(`---${name}_${nonce}---`);
    if (start === -1) return '';
    const from = start + name.length + nonce.length + 7;
    const end = raw.indexOf(`__END_${nonce}__`, from);
    if (end === -1) return '';
    return raw.slice(from, end).trim();
  };

  const diskLine = extract('DISK');
  if (diskLine) {
    const [avail, pct] = diskLine.split(/\s+/);
    result.diskAvailHuman = avail || '-';
    result.diskUsedPercent = Number((pct || '0').replace('%', '')) || 0;
    if (result.diskUsedPercent >= 95) {
      result.warnings.push(`Ruang disk kritis (${result.diskUsedPercent}% terpakai).`);
    }
  }

  if (result.dubiousOwnership) {
    result.warnings.push('Git menolak direktori (dubious ownership). Tambahkan ke git safe.directory.');
    return result;
  }

  result.isGitRepo = /^GIT_CHECK=true$/m.test(raw);
  if (!result.isGitRepo) {
    result.warnings.push('Direktori ini bukan repositori Git.');
    return result;
  }

  result.currentBranch = raw.match(/^BRANCH=(.*)$/m)?.[1]?.trim() || '';
  result.currentCommit = raw.match(/^COMMIT=([0-9a-f]{7,40})$/m)?.[1]?.trim() || '';
  result.currentCommitShort = raw.match(/^SHORT=([0-9a-f]{7,12})$/m)?.[1]?.trim() || result.currentCommit.slice(0, 7);
  result.currentCommitSubject = raw.match(/^SUBJECT=(.*)$/m)?.[1]?.trim() || '';
  const behindRaw = raw.match(/^BEHIND=(\d+)$/m)?.[1];
  if (behindRaw !== undefined) result.behindCount = Number(behindRaw);

  const dirtyRaw = extract('DIRTY');
  if (dirtyRaw) {
    result.dirtyFiles = dirtyRaw.split('\n').map((l) => l.trim()).filter(Boolean);
    result.isDirty = result.dirtyFiles.length > 0;
    if (result.isDirty) {
      result.warnings.push(`Terdapat ${result.dirtyFiles.length} perubahan lokal belum di-commit (working tree kotor).`);
    }
  }
  return result;
}

export function buildDeployScript(
  profile: DeployProfile,
  opts: { allowNonRoot?: boolean } = {},
): string {
  const errs = validateDeployProfile(profile);
  if (errs.length > 0) throw new Error(errs[0]);

  const lockSafeId = profile.id.replace(/[^a-zA-Z0-9_-]/g, '_').slice(0, 40) || 'app';
  const enabledSteps = profile.steps.filter((s) => s.enabled && s.command.trim());
  const usesLaravelDown =
    profile.preset === 'laravel' && enabledSteps.some((s) => /artisan\s+down\b/i.test(s.command));

  const lines: string[] = [
    'set -eu',
    'export PATH="$HOME/.bun/bin:$HOME/.local/bin:$PATH"',
    'if [ -s "$HOME/.nvm/nvm.sh" ]; then . "$HOME/.nvm/nvm.sh" >/dev/null 2>&1 || true; fi',
    `BOBA_BRANCH=${shellQuote(profile.branch)}`,
    `BOBA_APP_PATH=${shellQuote(profile.app_path)}`,
    `LOCK_PATH="/tmp/boba-deploy-$(id -u)-${lockSafeId}.lock"`,
    'USE_MKDIR_LOCK=0',
    'LARAVEL_WAS_DOWN=0',
    'boba_cleanup() {',
    usesLaravelDown
      ? '  if [ "$LARAVEL_WAS_DOWN" = "1" ]; then (cd "$BOBA_APP_PATH" && php artisan up >/dev/null 2>&1 || true); fi'
      : '  :',
    '  if [ "$USE_MKDIR_LOCK" = "1" ]; then rmdir "$LOCK_PATH.d" 2>/dev/null || true; fi',
    '}',
    'trap boba_cleanup EXIT INT TERM',
    'if [ -L "$LOCK_PATH" ]; then echo "DEPLOY_LOCK_UNSAFE: symlink terdeteksi."; exit 11; fi',
    'if command -v flock >/dev/null 2>&1; then',
    '  exec 9>"$LOCK_PATH"',
    '  flock -n 9 || { echo "DEPLOY_LOCKED: Deploy lain sedang berjalan untuk profil ini."; exit 11; }',
    'else',
    '  if mkdir "$LOCK_PATH.d" 2>/dev/null; then USE_MKDIR_LOCK=1; else echo "DEPLOY_LOCKED: Deploy lain sedang berjalan."; exit 11; fi',
    'fi',
    'cd "$BOBA_APP_PATH"',
    'PREV_SHA="$(git rev-parse HEAD 2>/dev/null || echo "")"',
    'echo "__BOBA_PREV_COMMIT__:$PREV_SHA"',
  ];

  void opts;

  for (const step of enabledSteps) {
    const safeStepId = step.id.replace(/[^a-zA-Z0-9_-]/g, '_');
    lines.push(`echo "__BOBA_STEP_START__:${safeStepId}"`);
    if (usesLaravelDown && /artisan\s+down\b/i.test(step.command)) {
      lines.push('LARAVEL_WAS_DOWN=1');
    }
    const runCmd = step.use_sudo ? `sudo -n sh -c ${shellQuote(step.command)}` : step.command;
    if (step.continue_on_error) {
      lines.push(
        `if ( ${runCmd} ); then echo "__BOBA_STEP_DONE__:${safeStepId}:0"; else _rc=$?; echo "__BOBA_STEP_DONE__:${safeStepId}:$_rc"; fi`,
      );
    } else {
      lines.push(
        `if ( ${runCmd} ); then echo "__BOBA_STEP_DONE__:${safeStepId}:0"; else _rc=$?; echo "__BOBA_STEP_DONE__:${safeStepId}:$_rc"; exit $_rc; fi`,
      );
    }
    if (usesLaravelDown && /artisan\s+up\b/i.test(step.command)) {
      lines.push('LARAVEL_WAS_DOWN=0');
    }
  }

  lines.push(
    'NEW_SHA="$(git rev-parse HEAD 2>/dev/null || echo "")"',
    'echo "__BOBA_NEW_COMMIT__:$NEW_SHA"',
  );

  if (profile.health_check_url) {
    const expectCode = profile.health_check_expect_status || 200;
    const qUrl = shellQuote(profile.health_check_url);
    lines.push(
      'echo "__BOBA_STEP_START__:__health__"',
      '_hc_ok=0; _hc_code="000"',
      'for _try in 1 2 3; do',
      `  _hc_code="$(curl -sS -o /dev/null -w '%{http_code}' --max-time 8 ${qUrl} 2>/dev/null || echo 000)"`,
      `  echo "Health check percobaan $_try: HTTP $_hc_code (target ${expectCode})"`,
      `  if [ "$_hc_code" = "${expectCode}" ]; then _hc_ok=1; break; fi`,
      '  sleep 2',
      'done',
      'echo "__BOBA_HEALTH_STATUS__:$_hc_code"',
      'if [ "$_hc_ok" = "1" ]; then echo "__BOBA_STEP_DONE__:__health__:0"; else echo "__BOBA_STEP_DONE__:__health__:1"; exit 1; fi',
    );
  }

  lines.push('echo "__BOBA_DEPLOY_OK__"');
  return lines.join('\n');
}

export function buildRollbackScript(
  profile: DeployProfile,
  targetCommitSha: string,
  rebuildSteps: DeployStep[] = [],
): string {
  if (!isValidRemoteAbsPath(profile.app_path)) throw new Error('Path aplikasi tidak valid.');
  if (!isValidCommitSha(targetCommitSha)) throw new Error('Commit SHA rollback tidak valid (harus 7-40 hex).');

  const lockSafeId = profile.id.replace(/[^a-zA-Z0-9_-]/g, '_').slice(0, 40) || 'app';
  const lines: string[] = [
    'set -eu',
    'export PATH="$HOME/.bun/bin:$HOME/.local/bin:$PATH"',
    'if [ -s "$HOME/.nvm/nvm.sh" ]; then . "$HOME/.nvm/nvm.sh" >/dev/null 2>&1 || true; fi',
    `BOBA_APP_PATH=${shellQuote(profile.app_path)}`,
    `TARGET_SHA=${shellQuote(targetCommitSha)}`,
    `LOCK_PATH="/tmp/boba-deploy-$(id -u)-${lockSafeId}.lock"`,
    'USE_MKDIR_LOCK=0',
    'trap \'if [ "$USE_MKDIR_LOCK" = "1" ]; then rmdir "$LOCK_PATH.d" 2>/dev/null || true; fi\' EXIT INT TERM',
    'if [ -L "$LOCK_PATH" ]; then echo "DEPLOY_LOCK_UNSAFE: symlink terdeteksi."; exit 11; fi',
    'if command -v flock >/dev/null 2>&1; then',
    '  exec 9>"$LOCK_PATH"',
    '  flock -n 9 || { echo "DEPLOY_LOCKED: Proses deploy/rollback lain sedang berjalan."; exit 11; }',
    'else',
    '  if mkdir "$LOCK_PATH.d" 2>/dev/null; then USE_MKDIR_LOCK=1; else echo "DEPLOY_LOCKED"; exit 11; fi',
    'fi',
    'cd "$BOBA_APP_PATH"',
    'echo "__BOBA_PREV_COMMIT__:$(git rev-parse HEAD 2>/dev/null || echo "")"',
    'echo "__BOBA_STEP_START__:__rollback_git__"',
    'git reset --hard "$TARGET_SHA"',
    'echo "__BOBA_STEP_DONE__:__rollback_git__:0"',
  ];

  for (const st of rebuildSteps) {
    if (!st.enabled || !st.command.trim() || /git\s+pull/i.test(st.command) || /migrate/i.test(st.command)) continue;
    const safeId = st.id.replace(/[^a-zA-Z0-9_-]/g, '_');
    const runCmd = st.use_sudo ? `sudo -n sh -c ${shellQuote(st.command)}` : st.command;
    lines.push(
      `echo "__BOBA_STEP_START__:${safeId}"`,
      `if ( ${runCmd} ); then echo "__BOBA_STEP_DONE__:${safeId}:0"; else _rc=$?; echo "__BOBA_STEP_DONE__:${safeId}:$_rc"; exit $_rc; fi`,
    );
  }

  lines.push(
    'echo "__BOBA_NEW_COMMIT__:$(git rev-parse HEAD 2>/dev/null || echo "")"',
    'echo "__BOBA_DEPLOY_OK__"',
  );
  return lines.join('\n');
}

export interface StepMarkerEvent {
  type: 'start' | 'done' | 'prev_commit' | 'new_commit' | 'health' | 'ok';
  stepId?: string;
  exitCode?: number;
  value?: string;
}

/**
 * Wraps a deploy/rollback script into chunked base64 staging with `command -v base64`,
 * `umask 077`, `mktemp`, verified decode (no pipe masking), and nonce exit-code marker.
 */
export function buildStreamedDeployWrapper(scriptText: string, nonce: string): string {
  const b64 = encodeUtf8Base64(scriptText);
  const chunks = splitBase64Chunks(b64);
  const lines: string[] = [
    'umask 077',
    'command -v base64 >/dev/null 2>&1 || { echo "BASE64_MISSING"; echo "__BOBA_EXIT_' + nonce + ':127__"; exit 127; }',
    '_b64tmp="$(mktemp)"',
    '_sctmp="$(mktemp)"',
    '_boba_dep_cleanup() { rm -f "$_b64tmp" "$_sctmp" 2>/dev/null || true; }',
    'trap _boba_dep_cleanup EXIT INT TERM',
  ];
  for (let i = 0; i < chunks.length; i++) {
    const op = i === 0 ? '>' : '>>';
    lines.push(`printf '%s' ${shellQuote(chunks[i]!)} ${op} "$_b64tmp"`);
  }
  lines.push(
    `if ! base64 -d "$_b64tmp" > "$_sctmp"; then echo "BASE64_DECODE_FAILED"; echo "__BOBA_EXIT_${nonce}:1__"; exit 1; fi`,
    'rm -f "$_b64tmp"',
    'if sh "$_sctmp"; then _brc=0; else _brc=$?; fi',
    'rm -f "$_sctmp"',
    `echo "__BOBA_EXIT_${nonce}:$_brc__"`,
    'exit "$_brc"',
  );
  return lines.join('\n');
}

function stripAnsiCodes(text: string): string {
  return text.replace(/\x1b\[[0-9;?]*[ -/]*[@-~]/g, '');
}

export function parseDeployStepMarkers(chunk: string): StepMarkerEvent[] {
  const events: StepMarkerEvent[] = [];
  for (const rawLine of stripAnsiCodes(chunk).split(/\r?\n/)) {
    const line = rawLine.trim();
    const sm = line.match(/__BOBA_STEP_START__:([a-zA-Z0-9_-]+)/);
    if (sm) {
      events.push({ type: 'start', stepId: sm[1]! });
      continue;
    }
    const dm = line.match(/__BOBA_STEP_DONE__:([a-zA-Z0-9_-]+):(\d+)/);
    if (dm) {
      events.push({ type: 'done', stepId: dm[1]!, exitCode: Number(dm[2]) });
      continue;
    }
    const pm = line.match(/__BOBA_PREV_COMMIT__:([0-9a-f]{7,40})/);
    if (pm) {
      events.push({ type: 'prev_commit', value: pm[1]! });
      continue;
    }
    const nm = line.match(/__BOBA_NEW_COMMIT__:([0-9a-f]{7,40})/);
    if (nm) {
      events.push({ type: 'new_commit', value: nm[1]! });
      continue;
    }
    const hm = line.match(/__BOBA_HEALTH_STATUS__:(\d{3})/);
    if (hm) {
      events.push({ type: 'health', value: hm[1]! });
      continue;
    }
    if (line.includes('__BOBA_DEPLOY_OK__')) {
      events.push({ type: 'ok' });
    }
  }
  return events;
}

/**
 * Stateful line-buffered marker parser safe across arbitrary PTY chunk boundaries.
 */
export function createDeployMarkerParser(): {
  push: (chunk: string) => StepMarkerEvent[];
  flush: () => StepMarkerEvent[];
} {
  let remainder = '';
  return {
    push(chunk: string): StepMarkerEvent[] {
      remainder += chunk;
      const lastNl = Math.max(remainder.lastIndexOf('\n'), remainder.lastIndexOf('\r'));
      if (lastNl === -1) return [];
      const complete = remainder.slice(0, lastNl + 1);
      remainder = remainder.slice(lastNl + 1);
      return parseDeployStepMarkers(complete);
    },
    flush(): StepMarkerEvent[] {
      if (!remainder) return [];
      const tail = remainder;
      remainder = '';
      return parseDeployStepMarkers(tail);
    },
  };
}
