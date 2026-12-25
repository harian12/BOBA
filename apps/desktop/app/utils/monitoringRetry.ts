/**
 * Helper utilities for Server Monitoring reconnect, error classification,
 * and exponential polling backoff.
 */

const DISCONNECTED_PATTERNS = [
  'session not found',
  'session closed',
  'failed to open exec channel',
  'broken pipe',
  'connection reset',
  'not connected',
  'disconnect',
  'channel closed',
  'eof',
];

export function isSessionDisconnectedError(err: unknown): boolean {
  const msg = String((err as any)?.message ?? err ?? '').toLowerCase();
  if (!msg) return false;
  return DISCONNECTED_PATTERNS.some((p) => msg.includes(p));
}

export function isTimeoutError(err: unknown): boolean {
  const msg = String((err as any)?.message ?? err ?? '').toLowerCase();
  return msg.includes('timeout') || msg.includes('timed out');
}

/**
 * Computes the delay before the next polling attempt.
 * - Normal operation (consecutiveFailures === 0) uses baseIntervalMs verbatim.
 * - Failures back off gently up to 10s so disconnected/overloaded hosts aren't hammered.
 */
export function computeRetryDelayMs(baseIntervalMs: number, consecutiveFailures: number): number {
  if (baseIntervalMs <= 0) return 0;
  if (consecutiveFailures <= 0) return baseIntervalMs;
  const maxDelay = Math.max(baseIntervalMs, 10_000);
  const multiplier = Math.pow(1.5, Math.min(consecutiveFailures, 6));
  return Math.min(maxDelay, Math.round(baseIntervalMs * multiplier));
}

export function describeMonitoringError(err: unknown): string {
  const raw = String((err as any)?.message ?? err ?? '').trim();
  if (!raw) return 'Gagal mengambil metrik server.';
  if (isSessionDisconnectedError(raw)) {
    return `Koneksi SSH terputus (${raw}). Klik Coba Lagi untuk menyambungkan ulang.`;
  }
  if (isTimeoutError(raw)) {
    return `Server lambat merespons (${raw}). Klik Coba Lagi atau kurangi frekuensi polling.`;
  }
  return `Gagal mengambil metrik server: ${raw}`;
}
