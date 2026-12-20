import { test } from 'node:test';
import assert from 'node:assert/strict';
import { formatDuration } from '../app/utils/formatDuration.ts';

test('formatDuration handles seconds, minutes, and hours cleanly', () => {
  assert.equal(formatDuration(0), '0d');
  assert.equal(formatDuration(-500), '0d');
  assert.equal(formatDuration(4_900), '4d');
  assert.equal(formatDuration(59_999), '59d');
  assert.equal(formatDuration(60_000), '1m 0d');
  assert.equal(formatDuration(125_400), '2m 5d');
  assert.equal(formatDuration(3_600_000), '1j 0m 0d');
  assert.equal(formatDuration(3_665_000), '1j 1m 5d');
  assert.equal(formatDuration(27_842_000), '7j 44m 2d');
});
