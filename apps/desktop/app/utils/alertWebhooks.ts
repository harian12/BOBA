import {
  shellQuote,
  isValidHttpUrl,
  isValidSystemdUnitSafe,
  isValidDockerRef,
  isValidDomainName,
  encodeUtf8Base64,
  splitBase64Chunks,
} from './shellSafe.ts';

export type WebhookChannelKind = 'telegram' | 'discord' | 'slack' | 'generic';

export interface WebhookChannelMeta {
  id: string;
  name: string;
  kind: WebhookChannelKind;
  enabled: boolean;
  telegramChatId?: string;
  minLevel: 'warn' | 'high' | 'critical';
  sendRecovery: boolean;
  hasSecret: boolean;
}

export interface AlertPayload {
  hostTitle: string;
  kind: 'escalation' | 'recovery' | 'test' | 'service' | 'ssl' | 'fail2ban' | 'backup';
  level: 'ok' | 'warn' | 'high' | 'critical';
  title: string;
  body: string;
  timestampIso: string;
}

export interface ServerWatcherConfig {
  enabled: boolean;
  intervalMinutes: 1 | 5 | 10 | 15 | 30;
  cooldownMinutes: number;
  remindHours: number;
  diskWarnPercent: number;
  ramWarnPercent: number;
  cpuWarnPercent: number;
  loadRatioWarn: number;
  watchedServices: string[];
  watchedContainers: string[];
  sslDomains: string[];
  sslWarnDays: number;
  fail2banSpikeThreshold: number;
  channelKind: WebhookChannelKind;
  telegramChatId?: string;
}

export interface ServerWatcherStatus {
  installed: boolean;
  enabled: boolean;
  cronSchedule: string;
  hasCurl: boolean;
  hasOpenSsl: boolean;
  hasJq: boolean;
  hasFlock: boolean;
  lastRunAt?: string;
  recentLog: string;
}

export function isValidTelegramChatId(chatId: string): boolean {
  const v = chatId.trim();
  return /^-?\d{5,20}$/.test(v);
}

export function isValidWebhookSecret(kind: WebhookChannelKind, secret: string): string | null {
  const v = secret.trim();
  if (!v || /[\r\n\0"\\]/.test(v)) return 'Secret / URL webhook tidak boleh kosong atau mengandung newline, tanda kutip, atau backslash.';
  if (kind === 'telegram') {
    if (/[\s/?#]/.test(v) || !v.includes(':')) {
      return 'Format Telegram Bot Token tidak valid (contoh: 123456789:AAH...).';
    }
    return null;
  }
  if (/\s/.test(v) || !isValidHttpUrl(v)) return 'URL webhook tidak valid.';
  if (kind !== 'generic' && !v.toLowerCase().startsWith('https://')) {
    return `Webhook ${kind} wajib menggunakan https://.`;
  }
  return null;
}

export function escapeTelegramHtml(text: string): string {
  return String(text ?? '')
    .split('&').join('&amp;')
    .split('<').join('&lt;')
    .split('>').join('&gt;');
}

const DISCORD_COLORS: Record<AlertPayload['level'], number> = {
  ok: 0x10b981,
  warn: 0xf59e0b,
  high: 0xf97316,
  critical: 0xef4444,
};

export function formatWebhookPayload(kind: WebhookChannelKind, payload: AlertPayload): string {
  const levelTag = payload.level.toUpperCase();
  if (kind === 'telegram') {
    const html = [
      `<b>[BOBA ${escapeTelegramHtml(levelTag)}] ${escapeTelegramHtml(payload.title)}</b>`,
      `Host: <code>${escapeTelegramHtml(payload.hostTitle)}</code>`,
      escapeTelegramHtml(payload.body),
      `<i>${escapeTelegramHtml(payload.timestampIso)}</i>`,
    ].join('\n');
    const clipped = html.length > 3900 ? `${html.slice(0, 3890)}...` : html;
    return JSON.stringify({
      text: clipped,
      parse_mode: 'HTML',
      disable_web_page_preview: true,
    });
  }
  if (kind === 'discord') {
    const desc = payload.body.length > 1900 ? `${payload.body.slice(0, 1890)}...` : payload.body;
    return JSON.stringify({
      content: '',
      embeds: [
        {
          title: `[${levelTag}] ${payload.title}`.slice(0, 250),
          description: desc,
          color: DISCORD_COLORS[payload.level],
          fields: [{ name: 'Host', value: payload.hostTitle.slice(0, 200), inline: true }],
          timestamp: payload.timestampIso,
        },
      ],
    });
  }
  if (kind === 'slack') {
    const text = `[BOBA ${levelTag}] ${payload.hostTitle} - ${payload.title}\n${payload.body}`;
    return JSON.stringify({ text: text.slice(0, 3000) });
  }
  return JSON.stringify({
    source: 'boba-desktop',
    ...payload,
  });
}

export function validateWatcherConfig(config: ServerWatcherConfig, secret?: string): string[] {
  const errs: string[] = [];
  if (![1, 5, 10, 15, 30].includes(config.intervalMinutes)) {
    errs.push('Interval watcher harus 1, 5, 10, 15, atau 30 menit.');
  }
  const checkPct = (val: number, label: string) => {
    if (!Number.isFinite(val) || val < 1 || val > 100) {
      errs.push(`Ambang ${label} harus antara 1 dan 100%.`);
    }
  };
  checkPct(config.diskWarnPercent, 'Disk');
  checkPct(config.ramWarnPercent, 'RAM');
  checkPct(config.cpuWarnPercent, 'CPU');
  if (!Number.isFinite(config.sslWarnDays) || config.sslWarnDays < 1 || config.sslWarnDays > 365) {
    errs.push('Ambang SSL harus antara 1 dan 365 hari.');
  }
  for (const svc of config.watchedServices) {
    if (!isValidSystemdUnitSafe(svc)) errs.push(`Nama service tidak valid: ${svc}`);
  }
  for (const c of config.watchedContainers) {
    if (!isValidDockerRef(c)) errs.push(`Nama container tidak valid: ${c}`);
  }
  for (const d of config.sslDomains) {
    if (!isValidDomainName(d)) errs.push(`Domain SSL tidak valid: ${d}`);
  }
  if (config.channelKind === 'telegram' && !isValidTelegramChatId(config.telegramChatId || '')) {
    errs.push('Telegram Chat ID tidak valid.');
  }
  if (secret !== undefined && secret.trim()) {
    const sErr = isValidWebhookSecret(config.channelKind, secret);
    if (sErr) errs.push(sErr);
  }
  return errs;
}

export function shouldDispatchLevel(
  level: AlertPayload['level'],
  minLevel: WebhookChannelMeta['minLevel'],
  kind: AlertPayload['kind'],
  sendRecovery: boolean,
): boolean {
  if (kind === 'test') return true;
  if (kind === 'recovery') return sendRecovery;
  const order: Record<string, number> = { ok: 0, warn: 1, high: 2, critical: 3 };
  return (order[level] || 0) >= (order[minLevel] || 1);
}

/**
 * Generates the standalone POSIX `/bin/sh` 24/7 watcher script.
 * Secrets are read from `/etc/boba-watcher/secret.env` (`0600`) and fed to `curl -K -` via stdin
 * so tokens/URLs NEVER appear in `ps aux` or crontab.
 */
export function buildWatcherScript(config: ServerWatcherConfig): string {
  const errs = validateWatcherConfig(config);
  if (errs.length > 0) throw new Error(errs[0]);

  const servicesStr = config.watchedServices.join(' ');
  const containersStr = config.watchedContainers.join(' ');
  const domainsStr = config.sslDomains.join(' ');
  const cooldownSec = Math.max(60, Math.round((config.cooldownMinutes || 60) * 60));
  const remindSec = Math.max(0, Math.round((config.remindHours || 0) * 3600));

  const lines: string[] = [
    '#!/bin/sh',
    'set -eu',
    'umask 077',
    'export LC_ALL=C',
    'SECRET_FILE="/etc/boba-watcher/secret.env"',
    'STATE_DIR="/var/lib/boba-watcher/state"',
    'LOG_FILE="/var/log/boba-watcher.log"',
    'LOCK_FILE="/var/lock/boba-watcher.lock"',
    'mkdir -p "$STATE_DIR" "$(dirname "$LOCK_FILE")"',
    'USE_MKDIR_LOCK=0',
    'trap \'[ "$USE_MKDIR_LOCK" = "1" ] && rmdir "$LOCK_FILE.d" 2>/dev/null || true\' EXIT INT TERM',
    'if command -v flock >/dev/null 2>&1; then',
    '  exec 9>"$LOCK_FILE"',
    '  flock -n 9 || exit 0',
    'else',
    '  mkdir "$LOCK_FILE.d" 2>/dev/null && USE_MKDIR_LOCK=1 || exit 0',
    'fi',
    '[ -r "$SECRET_FILE" ] || { echo "$(date -u +%FT%TZ) secret.env missing" >> "$LOG_FILE"; exit 1; }',
    '. "$SECRET_FILE"',
    'HOST_LABEL="$(hostname -f 2>/dev/null || hostname)"',
    'NOW_EPOCH="$(date +%s)"',
    `COOLDOWN_SEC=${cooldownSec}`,
    `REMIND_SEC=${remindSec}`,
    'json_escape() {',
    `  if command -v jq >/dev/null 2>&1; then jq -Rn --arg s "$1" '$s';`,
    `  elif command -v python3 >/dev/null 2>&1; then python3 -c 'import json,sys; print(json.dumps(sys.argv[1]))' "$1";`,
    `  else printf '"%s"' "$(printf '%s' "$1" | sed 's/\\\\/\\\\\\\\/g; s/"/\\\\"/g' | tr '\\n\\r\\t' '   ')"; fi`,
    '}',
    'send_alert() {',
    '  _msg="$1"',
    '  echo "$(date -u +%FT%TZ) ALERT: $_msg" >> "$LOG_FILE"',
    '  command -v curl >/dev/null 2>&1 || return 0',
    '  _esc_msg="$(json_escape "$_msg")"',
    '  case "${BOBA_CHANNEL_KIND:-generic}" in',
    '    telegram)',
    '      _url="https://api.telegram.org/bot${BOBA_WEBHOOK_SECRET}/sendMessage"',
    '      _body="{\\"chat_id\\":\\"${BOBA_TELEGRAM_CHAT_ID}\\",\\"text\\":$_esc_msg}"',
    '      ;;',
    '    discord)',
    '      _url="${BOBA_WEBHOOK_SECRET}"',
    '      _body="{\\"content\\":$_esc_msg}"',
    '      ;;',
    '    *)',
    '      _url="${BOBA_WEBHOOK_SECRET}"',
    '      _body="{\\"text\\":$_esc_msg}"',
    '      ;;',
    '  esac',
  `  _safe_url="$(printf '%s' "$_url" | sed 's/\\\\/\\\\\\\\/g; s/"/\\\\"/g')"`,
  `  printf 'url = "%s"\\n' "$_safe_url" | curl -sS --max-time 10 -K - -H "Content-Type: application/json" -d "$_body" >/dev/null 2>&1 || echo "$(date -u +%FT%TZ) curl failed" >> "$LOG_FILE"`,
    '}',
    'check_metric() {',
    '  _key="$1"; _state="$2"; _desc="$3"',
    '  _sfile="$STATE_DIR/$(printf "%s" "$_key" | tr -c "a-zA-Z0-9_-" "_").state"',
    '  _prev="ok"; _last=0',
    '  if [ -r "$_sfile" ]; then _prev="$(awk "{print \\$1}" "$_sfile")"; _last="$(awk "{print \\$2}" "$_sfile")"; fi',
    '  [ -n "$_last" ] || _last=0',
    '  _elapsed=$((NOW_EPOCH - _last))',
    '  if [ "$_state" != "$_prev" ]; then',
    '    if [ "$_elapsed" -ge "$COOLDOWN_SEC" ] || [ "$_last" = "0" ]; then',
    '      echo "$_state $NOW_EPOCH" > "$_sfile"',
    '      if [ "$_state" = "alert" ]; then send_alert "[$HOST_LABEL] PERINGATAN: $_desc"; else send_alert "[$HOST_LABEL] PULIH: $_desc"; fi',
    '    fi',
    '  elif [ "$_state" = "alert" ] && [ "$REMIND_SEC" -gt 0 ] && [ "$_elapsed" -ge "$REMIND_SEC" ]; then',
    '    echo "$_state $NOW_EPOCH" > "$_sfile"',
    '    send_alert "[$HOST_LABEL] PENGINGAT: $_desc"',
    '  fi',
    '}',
    '# Disk',
    `DISK_PCT="$( (df -P / 2>/dev/null || df /) | awk 'NR==2{gsub(/%/,"",$5); print $5+0}' )"`,
    `if [ "$DISK_PCT" -ge ${Math.round(config.diskWarnPercent)} ]; then check_metric "disk" "alert" "Disk / mencapai \${DISK_PCT}%"; else check_metric "disk" "ok" "Disk / normal (\${DISK_PCT}%)"; fi`,
    '# RAM',
    'if [ -r /proc/meminfo ]; then',
    '  RAM_PCT="$(awk \'/^MemTotal:/{t=$2} /^MemAvailable:/{a=$2} END{if(t>0) printf "%d", ((t-a)*100)/t; else print 0}\' /proc/meminfo)"',
    `  if [ "$RAM_PCT" -ge ${Math.round(config.ramWarnPercent)} ]; then check_metric "ram" "alert" "RAM mencapai \${RAM_PCT}%"; else check_metric "ram" "ok" "RAM normal (\${RAM_PCT}%)"; fi`,
    'fi',
    '# CPU (short 0.5s delta sample)',
    'if [ -r /proc/stat ]; then',
    '  _c1="$(grep \'^cpu \' /proc/stat | head -n 1)"',
    '  sleep 0.5',
    '  _c2="$(grep \'^cpu \' /proc/stat | head -n 1)"',
    '  CPU_PCT="$(awk -v a="$_c1" -v b="$_c2" \'BEGIN{split(a,x); split(b,y); t1=x[2]+x[3]+x[4]+x[5]+x[6]+x[7]+x[8]; t2=y[2]+y[3]+y[4]+y[5]+y[6]+y[7]+y[8]; i1=x[5]+x[6]; i2=y[5]+y[6]; dt=t2-t1; if(dt>0) printf "%d", ((dt-(i2-i1))*100)/dt; else print 0}\')"',
    `  if [ "$CPU_PCT" -ge ${Math.round(config.cpuWarnPercent)} ]; then check_metric "cpu" "alert" "CPU mencapai \${CPU_PCT}%"; else check_metric "cpu" "ok" "CPU normal (\${CPU_PCT}%)"; fi`,
    'fi',
    '# Load ratio',
    'CORES="$(nproc 2>/dev/null || echo 1)"',
    'LOAD_OVER="$(awk -v c="$CORES" -v w="' + Number(config.loadRatioWarn || 1.5).toFixed(2) + '" \'{if(($1/c)>=w) print 1; else print 0}\' /proc/loadavg 2>/dev/null || echo 0)"',
    'LOAD1="$(awk \'{print $1}\' /proc/loadavg 2>/dev/null || echo 0)"',
    'if [ "$LOAD_OVER" = "1" ]; then check_metric "load" "alert" "Load $LOAD1 tinggi ($CORES core)"; else check_metric "load" "ok" "Load $LOAD1 normal"; fi',
  ];

  if (config.fail2banSpikeThreshold > 0) {
    lines.push(
      '# Fail2ban total banned spike',
      'if command -v fail2ban-client >/dev/null 2>&1; then',
      '  _f2b_tot="$(fail2ban-client status 2>/dev/null | awk -F\'Jail list:\' \'NF>1{print $2}\' | tr \',\' \' \' | while IFS= read -r _jl; do for _j in $_jl; do fail2ban-client status "$_j" 2>/dev/null | awk -F\'Currently banned:\' \'NF>1{print $2+0}\'; done; done | awk \'{s+=$1} END{print s+0}\')"',
      `  if [ "\${_f2b_tot:-0}" -ge ${Math.round(config.fail2banSpikeThreshold)} ]; then check_metric "f2b_spike" "alert" "Fail2ban currently banned tinggi (\${_f2b_tot})"; else check_metric "f2b_spike" "ok" "Fail2ban banned normal (\${_f2b_tot})"; fi`,
      'fi',
    );
  }

  lines.push(
    '# Backup Center latest failure check (Plan 05 integration)',
    'if [ -d /var/lib/boba-backup/history ]; then',
    '  _bk_fail="$(for _hf in /var/lib/boba-backup/history/*.jsonl; do [ -f "$_hf" ] && tail -n 1 "$_hf"; done | grep -c \'"status":"failed"\' || true)"',
    '  if [ "${_bk_fail:-0}" -gt 0 ]; then check_metric "backup_center" "alert" "$_bk_fail job Backup Center gagal pada eksekusi terakhir"; else check_metric "backup_center" "ok" "Semua job Backup Center terakhir sukses"; fi',
    'fi',
  );

  if (servicesStr) {
    lines.push(
      'if [ -d /run/systemd/system ] && command -v systemctl >/dev/null 2>&1; then',
      `  for _svc in ${config.watchedServices.map((u) => shellQuote(u)).join(' ')}; do`,
      '    if systemctl is-active --quiet "$_svc" 2>/dev/null; then check_metric "svc_$_svc" "ok" "Service $_svc aktif"; else check_metric "svc_$_svc" "alert" "Service $_svc tidak aktif!"; fi',
      '  done',
      'fi',
    );
  }

  if (containersStr) {
    lines.push(
      'if command -v docker >/dev/null 2>&1; then',
      `  for _ctr in ${config.watchedContainers.map((c) => shellQuote(c)).join(' ')}; do`,
      '    _st="$(docker inspect -f "{{.State.Running}}" "$_ctr" 2>/dev/null || echo false)"',
      '    if [ "$_st" = "true" ]; then check_metric "ctr_$_ctr" "ok" "Container $_ctr berjalan"; else check_metric "ctr_$_ctr" "alert" "Container $_ctr berhenti!"; fi',
      '  done',
      'fi',
    );
  }

  if (domainsStr) {
    lines.push(
      'if command -v openssl >/dev/null 2>&1; then',
      '  _to_cmd=""',
      '  if command -v timeout >/dev/null 2>&1; then',
      '    if timeout 1 true >/dev/null 2>&1; then _to_cmd="timeout 5"; else _to_cmd="timeout -t 5"; fi',
      '  fi',
      `  for _dom in ${config.sslDomains.map((d) => shellQuote(d)).join(' ')}; do`,
      '    _end="$(echo | $_to_cmd openssl s_client -servername "$_dom" -connect "$_dom:443" 2>/dev/null | openssl x509 -noout -enddate 2>/dev/null | cut -d= -f2 || true)"',
      '    [ -n "$_end" ] || _end="$(echo | $_to_cmd openssl s_client -servername "$_dom" -connect "127.0.0.1:443" 2>/dev/null | openssl x509 -noout -enddate 2>/dev/null | cut -d= -f2 || true)"',
      '    if [ -n "$_end" ]; then',
      '      _exp="$(date -d "$_end" +%s 2>/dev/null || true)"',
      '      if [ -z "$_exp" ] && command -v python3 >/dev/null 2>&1; then _exp="$(python3 -c \'import sys,email.utils; print(int(email.utils.parsedate_to_datetime(sys.argv[1]).timestamp()))\' "$_end" 2>/dev/null || echo 0)"; fi',
      '      [ -n "$_exp" ] || _exp=0',
      '      if [ "$_exp" -gt 0 ]; then',
      '        _days=$(( (_exp - NOW_EPOCH) / 86400 ))',
      `        if [ "$_days" -lt ${Math.max(1, Math.round(config.sslWarnDays))} ]; then check_metric "ssl_$_dom" "alert" "SSL $_dom sisa \${_days} hari"; else check_metric "ssl_$_dom" "ok" "SSL $_dom valid (\${_days} hari)"; fi`,
      '      fi',
      '    fi',
      '  done',
      'fi',
    );
  }

  lines.push(
    '# Rotate watcher log > 1 MB',
    'if [ -f "$LOG_FILE" ] && [ "$(wc -c "$LOG_FILE" | awk \'{print $1}\')" -gt 1048576 ]; then tail -n 500 "$LOG_FILE" > "$LOG_FILE.tmp" && mv -f "$LOG_FILE.tmp" "$LOG_FILE"; fi',
    'echo "$(date -u +%FT%TZ)" > "$STATE_DIR/last_run"',
  );

  return `${lines.join('\n')}\n`;
}

function emitChunkedFile(targetPath: string, content: string, mode: string, s: string): string[] {
  const b64 = encodeUtf8Base64(content);
  const chunks = splitBase64Chunks(b64);
  const lines = [
    'command -v base64 >/dev/null 2>&1 || { echo "BASE64_MISSING"; exit 1; }',
    `_bt="$(${s}mktemp)"`,
    `_ot="$(${s}mktemp)"`,
  ];
  for (let i = 0; i < chunks.length; i++) {
    const op = i === 0 ? '>' : '>>';
    lines.push(`printf '%s' ${shellQuote(chunks[i]!)} | ${s}sh -c 'cat ${op} "$1"' _ "$_bt"`);
  }
  lines.push(
    `${s}sh -c 'base64 -d "$1" > "$2"' _ "$_bt" "$_ot" || { ${s}rm -f "$_bt" "$_ot"; exit 1; }`,
    `${s}chmod ${mode} "$_ot"`,
    `${s}mv -f "$_ot" ${shellQuote(targetPath)}`,
    `${s}rm -f "$_bt"`,
    '_bt=""; _ot=""',
  );
  return lines;
}

export function buildWatcherInstallCommand(
  config: ServerWatcherConfig,
  secret: string,
  useSudo = false,
): string {
  const errs = validateWatcherConfig(config, secret);
  if (errs.length > 0) throw new Error(errs[0]);
  const s = useSudo ? 'sudo -n ' : '';
  const script = buildWatcherScript(config);
  const secretEnv = [
    `BOBA_CHANNEL_KIND=${shellQuote(config.channelKind)}`,
    `BOBA_WEBHOOK_SECRET=${shellQuote(secret.trim())}`,
    config.telegramChatId ? `BOBA_TELEGRAM_CHAT_ID=${shellQuote(config.telegramChatId.trim())}` : 'BOBA_TELEGRAM_CHAT_ID=""',
  ].join('\n') + '\n';
  const cronExpr = `*/${config.intervalMinutes} * * * *`;
  const cronFile = `# Managed by BOBA Watcher\n${cronExpr} root /usr/local/lib/boba-watcher/watch.sh\n`;

  return [
    'set -eu',
    'umask 077',
    '_bt=""; _ot=""',
    `_boba_wh_cleanup() { [ -n "$_bt" ] && ${s}rm -f "$_bt" 2>/dev/null || true; [ -n "$_ot" ] && ${s}rm -f "$_ot" 2>/dev/null || true; }`,
    'trap _boba_wh_cleanup EXIT INT TERM',
    `${s}mkdir -p /etc/boba-watcher /usr/local/lib/boba-watcher /var/lib/boba-watcher/state`,
    ...emitChunkedFile('/etc/boba-watcher/secret.env', secretEnv, '600', s),
    ...emitChunkedFile('/usr/local/lib/boba-watcher/watch.sh', script, '700', s),
    config.enabled
      ? emitChunkedFile('/etc/cron.d/boba-watcher', cronFile, '644', s).join('\n')
      : `${s}rm -f /etc/cron.d/boba-watcher`,
    'echo "WATCHER_INSTALLED"',
  ].join('\n');
}

export function buildWatcherStatusCommand(useSudo = false): string {
  const s = useSudo ? 'sudo -n ' : '';
  return [
    'export LC_ALL=C',
    `if ${s}test -f /usr/local/lib/boba-watcher/watch.sh; then echo "INSTALLED=1"; else echo "INSTALLED=0"; fi`,
    `if ${s}test -f /etc/cron.d/boba-watcher; then echo "ENABLED=1"; ${s}grep -v '^#' /etc/cron.d/boba-watcher | head -n 1 | sed 's/^/CRON=/'; else echo "ENABLED=0"; fi`,
    'command -v curl >/dev/null 2>&1 && echo "CURL=1" || echo "CURL=0"',
    'command -v openssl >/dev/null 2>&1 && echo "OPENSSL=1" || echo "OPENSSL=0"',
    'command -v jq >/dev/null 2>&1 && echo "JQ=1" || echo "JQ=0"',
    'command -v flock >/dev/null 2>&1 && echo "FLOCK=1" || echo "FLOCK=0"',
    `${s}test -f /var/lib/boba-watcher/state/last_run && echo "LAST_RUN=$(${s}cat /var/lib/boba-watcher/state/last_run)" || true`,
    'echo "---LOG---"',
    `${s}test -f /var/log/boba-watcher.log && ${s}tail -n 40 /var/log/boba-watcher.log || true`,
  ].join('\n');
}

export function parseWatcherStatus(raw: string): ServerWatcherStatus {
  const parts = raw.split('---LOG---');
  const head = parts[0] || '';
  const recentLog = (parts[1] || '').trim();
  return {
    installed: /^INSTALLED=1$/m.test(head),
    enabled: /^ENABLED=1$/m.test(head),
    cronSchedule: head.match(/^CRON=(.*)$/m)?.[1]?.trim() || '',
    hasCurl: /^CURL=1$/m.test(head),
    hasOpenSsl: /^OPENSSL=1$/m.test(head),
    hasJq: /^JQ=1$/m.test(head),
    hasFlock: /^FLOCK=1$/m.test(head),
    lastRunAt: head.match(/^LAST_RUN=(.*)$/m)?.[1]?.trim(),
    recentLog,
  };
}

export function buildWatcherRemoveCommand(useSudo = false): string {
  const s = useSudo ? 'sudo -n ' : '';
  return [
    'set -eu',
    `${s}rm -f /etc/cron.d/boba-watcher /usr/local/lib/boba-watcher/watch.sh /etc/boba-watcher/secret.env`,
    'echo "WATCHER_REMOVED"',
  ].join('\n');
}
