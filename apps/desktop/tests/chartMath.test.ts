import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  buildAreaPath,
  buildMonotonePath,
  formatBytesPerSec,
  formatMb,
  niceCeiling
} from '../app/utils/chartMath.ts';

test('buildMonotonePath handles empty, single, and two-point inputs', () => {
  assert.equal(buildMonotonePath([]), '');
  assert.equal(buildMonotonePath([{ x: 10, y: 20 }]), 'M 10.00 20.00');
  assert.equal(
    buildMonotonePath([
      { x: 0, y: 100 },
      { x: 50, y: 20 }
    ]),
    'M 0.00 100.00 L 50.00 20.00'
  );
});

test('buildMonotonePath never overshoots spike boundaries', () => {
  // Sharp spike 0 -> 100 -> 0 (in SVG coordinates: 100 -> 0 -> 100).
  const pts = [
    { x: 0, y: 100 },
    { x: 20, y: 100 },
    { x: 40, y: 0 },
    { x: 60, y: 100 },
    { x: 80, y: 100 }
  ];
  const d = buildMonotonePath(pts, 0, 100);
  assert.ok(d.startsWith('M 0.00 100.00'));
  assert.ok(d.includes('C '), 'expected cubic Bezier segments');

  // Every emitted y coordinate in the path must stay within [0, 100].
  const nums = d.match(/-?\d+(\.\d+)?/g)?.map(Number) ?? [];
  assert.ok(nums.length >= 2);
  for (let i = 1; i < nums.length; i += 2) {
    const y = nums[i]!;
    assert.ok(y >= 0 && y <= 100, `y=${y} overshot bounds [0, 100]`);
  }
});

test('buildMonotonePath skips NaN and Infinity points safely', () => {
  const d = buildMonotonePath([
    { x: 0, y: 10 },
    { x: 10, y: Number.NaN },
    { x: 20, y: Number.POSITIVE_INFINITY },
    { x: 30, y: 40 }
  ]);
  assert.equal(d, 'M 0.00 10.00 L 30.00 40.00');
});

test('buildAreaPath closes cleanly along the baseline', () => {
  const d = buildAreaPath(
    [
      { x: 10, y: 50 },
      { x: 50, y: 20 }
    ],
    100
  );
  assert.ok(d.endsWith('L 50.00 100.00 L 10.00 100.00 Z'));
  assert.equal(buildAreaPath([{ x: 10, y: 50 }], 100), '');
});

test('niceCeiling produces clean human-readable axis ceilings', () => {
  assert.equal(niceCeiling(0, 1), 1);
  assert.equal(niceCeiling(1.2, 1), 2);
  assert.equal(niceCeiling(2.3, 1), 2.5);
  assert.equal(niceCeiling(4.1, 1), 5);
  assert.equal(niceCeiling(7.8, 1), 10);
  assert.equal(niceCeiling(1500, 1024), 2000);
});

test('formatBytesPerSec and formatMb format edge cases cleanly', () => {
  assert.equal(formatBytesPerSec(0), '0 B/s');
  assert.equal(formatBytesPerSec(-50), '0 B/s');
  assert.equal(formatBytesPerSec(512), '512 B/s');
  assert.equal(formatBytesPerSec(2048), '2.0 KB/s');
  assert.equal(formatBytesPerSec(25 * 1024), '25 KB/s');
  assert.equal(formatBytesPerSec(5 * 1024 * 1024), '5.0 MB/s');
  assert.equal(formatBytesPerSec(25 * 1024 * 1024), '25 MB/s');

  assert.equal(formatMb(0), '0 MB');
  assert.equal(formatMb(512), '512 MB');
  assert.equal(formatMb(2048), '2.00 GB');
  assert.equal(formatMb(16384), '16.0 GB');
});
