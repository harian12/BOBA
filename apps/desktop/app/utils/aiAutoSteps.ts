export const DEFAULT_MAX_AUTO_STEPS = 50;
export const AUTO_STEP_PRESETS = [15, 30, 50, 100, 0] as const;
export const MAX_CUSTOM_AUTO_STEPS = 500;

/**
 * Normalize an auto-step limit configuration value.
 * `0` means unlimited automatic steps; positive integers are clamped to `MAX_CUSTOM_AUTO_STEPS`.
 */
export function normalizeMaxAutoSteps(raw: unknown): number {
  if (raw === null || raw === undefined || raw === '') {
    return DEFAULT_MAX_AUTO_STEPS;
  }
  const n = Number(raw);
  if (!Number.isFinite(n) || n < 0) {
    return DEFAULT_MAX_AUTO_STEPS;
  }
  const floored = Math.floor(n);
  if (floored === 0) {
    return 0;
  }
  return Math.min(MAX_CUSTOM_AUTO_STEPS, Math.max(1, floored));
}

/**
 * Check whether the autonomous loop has reached its configured step limit.
 */
export function hasReachedAutoStepLimit(stepCount: number, maxAutoSteps: number): boolean {
  const limit = normalizeMaxAutoSteps(maxAutoSteps);
  if (limit === 0) {
    return false;
  }
  return stepCount >= limit;
}

/**
 * Check whether the last raw message in a thread is an unanswered `tool` output.
 */
export function hasPendingToolResult(rawMessages: ReadonlyArray<{ role: string }>): boolean {
  return rawMessages.length > 0 && rawMessages[rawMessages.length - 1]?.role === 'tool';
}
