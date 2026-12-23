/**
 * Pure pixel-space math & formatting helpers for server telemetry charts.
 *
 * Kept framework-free so every calculation (monotone spline clamping,
 * nice axis ceilings, rate formatting) can be unit-tested via `node --test`.
 */

export interface PlotPoint {
  x: number;
  y: number;
}

/**
 * Compute a Fritsch-Carlson monotone cubic Hermite SVG path.
 *
 * Unlike Catmull-Rom splines, monotone cubic interpolation guarantees the curve
 * stays strictly within the range of neighbouring samples — a spike from 0% to
 * 95% and back to 0% will never dip below 0% or bulge past 100%.
 */
export function buildMonotonePath(points: PlotPoint[], yMin?: number, yMax?: number): string {
  const valid = points.filter((p) => Number.isFinite(p.x) && Number.isFinite(p.y));
  if (valid.length === 0) return '';
  if (valid.length === 1) {
    const p = valid[0]!;
    return `M ${p.x.toFixed(2)} ${p.y.toFixed(2)}`;
  }

  const n = valid.length;
  const clampY = (y: number) => {
    let out = y;
    if (yMin !== undefined) out = Math.max(yMin, out);
    if (yMax !== undefined) out = Math.min(yMax, out);
    return out;
  };

  if (n === 2) {
    const a = valid[0]!;
    const b = valid[1]!;
    return `M ${a.x.toFixed(2)} ${clampY(a.y).toFixed(2)} L ${b.x.toFixed(2)} ${clampY(b.y).toFixed(2)}`;
  }

  const dx: number[] = new Array(n - 1);
  const dy: number[] = new Array(n - 1);
  const m: number[] = new Array(n - 1);

  for (let i = 0; i < n - 1; i++) {
    const p0 = valid[i]!;
    const p1 = valid[i + 1]!;
    dx[i] = Math.max(1e-6, p1.x - p0.x);
    dy[i] = p1.y - p0.y;
    m[i] = dy[i]! / dx[i]!;
  }

  const t: number[] = new Array(n).fill(0);
  t[0] = m[0]!;
  t[n - 1] = m[n - 2]!;

  for (let i = 1; i < n - 1; i++) {
    const mPrev = m[i - 1]!;
    const mNext = m[i]!;
    if (mPrev === 0 || mNext === 0 || (mPrev > 0) !== (mNext > 0)) {
      t[i] = 0;
    } else {
      const dxPrev = dx[i - 1]!;
      const dxNext = dx[i]!;
      const w1 = 2 * dxNext + dxPrev;
      const w2 = dxNext + 2 * dxPrev;
      t[i] = (w1 + w2) / (w1 / mPrev + w2 / mNext);
    }
  }

  // Enforce Fritsch-Carlson overshoot condition on every segment.
  for (let i = 0; i < n - 1; i++) {
    const mi = m[i]!;
    if (Math.abs(mi) < 1e-12) {
      t[i] = 0;
      t[i + 1] = 0;
      continue;
    }
    const a = t[i]! / mi;
    const b = t[i + 1]! / mi;
    const sumSq = a * a + b * b;
    if (sumSq > 9) {
      const scale = 3 / Math.sqrt(sumSq);
      t[i] = scale * a * mi;
      t[i + 1] = scale * b * mi;
    }
  }

  let d = `M ${valid[0]!.x.toFixed(2)} ${clampY(valid[0]!.y).toFixed(2)}`;
  for (let i = 0; i < n - 1; i++) {
    const p0 = valid[i]!;
    const p1 = valid[i + 1]!;
    const h = dx[i]!;
    const cp1x = p0.x + h / 3;
    const cp1y = clampY(p0.y + (t[i]! * h) / 3);
    const cp2x = p1.x - h / 3;
    const cp2y = clampY(p1.y - (t[i + 1]! * h) / 3);
    d += ` C ${cp1x.toFixed(2)} ${cp1y.toFixed(2)}, ${cp2x.toFixed(2)} ${cp2y.toFixed(2)}, ${p1.x.toFixed(2)} ${clampY(p1.y).toFixed(2)}`;
  }
  return d;
}

/** Close a line path cleanly down to the baseline for an area gradient fill. */
export function buildAreaPath(points: PlotPoint[], baselineY: number, yMin?: number, yMax?: number): string {
  const valid = points.filter((p) => Number.isFinite(p.x) && Number.isFinite(p.y));
  if (valid.length < 2) return '';
  const line = buildMonotonePath(valid, yMin, yMax);
  const firstX = valid[0]!.x.toFixed(2);
  const lastX = valid[valid.length - 1]!.x.toFixed(2);
  const base = baselineY.toFixed(2);
  return `${line} L ${lastX} ${base} L ${firstX} ${base} Z`;
}

/** Choose a human-readable ceiling (1, 2, 2.5, 5, 10 × 10^n) >= value. */
export function niceCeiling(value: number, floor: number = 1): number {
  const target = Math.max(floor, Number.isFinite(value) ? value : floor);
  if (target <= 0) return floor;
  const exp = Math.floor(Math.log10(target));
  const base = Math.pow(10, exp);
  const frac = target / base;
  let nice: number;
  if (frac <= 1) nice = 1;
  else if (frac <= 2) nice = 2;
  else if (frac <= 2.5) nice = 2.5;
  else if (frac <= 5) nice = 5;
  else nice = 10;
  return nice * base;
}

/** Format network throughput in Indonesian-friendly compact units. */
export function formatBytesPerSec(bps: number): string {
  const v = Number.isFinite(bps) && bps > 0 ? bps : 0;
  if (v < 1024) return `${Math.round(v)} B/s`;
  if (v < 1024 * 1024) return `${(v / 1024).toFixed(v < 10 * 1024 ? 1 : 0)} KB/s`;
  if (v < 1024 * 1024 * 1024) return `${(v / (1024 * 1024)).toFixed(v < 10 * 1024 * 1024 ? 1 : 0)} MB/s`;
  return `${(v / (1024 * 1024 * 1024)).toFixed(2)} GB/s`;
}

/** Format megabytes as compact MB or GB string. */
export function formatMb(mb: number): string {
  const v = Number.isFinite(mb) && mb > 0 ? mb : 0;
  if (v >= 1024) {
    const gb = v / 1024;
    return `${gb >= 10 ? gb.toFixed(1) : gb.toFixed(2)} GB`;
  }
  return `${Math.round(v)} MB`;
}
