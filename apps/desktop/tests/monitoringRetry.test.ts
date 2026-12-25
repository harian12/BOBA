import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  computeRetryDelayMs,
  describeMonitoringError,
  isSessionDisconnectedError,
  isTimeoutError,
} from '../app/utils/monitoringRetry.ts';

test('isSessionDisconnectedError detects lost or dead SSH sessions', () => {
  assert.equal(isSessionDisconnectedError('Session not found'), true);
  assert.equal(isSessionDisconnectedError(new Error('Session closed: channel dropped')), true);
  assert.equal(isSessionDisconnectedError('Failed to open exec channel: Disconnect'), true);
  assert.equal(isSessionDisconnectedError('Broken pipe'), true);
  assert.equal(isSessionDisconnectedError('Perintah timeout setelah 15 detik'), false);
  assert.equal(isSessionDisconnectedError('Permission denied'), false);
});

test('isTimeoutError detects timeout responses', () => {
  assert.equal(isTimeoutError('Perintah timeout setelah 15 detik'), true);
  assert.equal(isTimeoutError('SSH handshake timed out after 25s'), true);
  assert.equal(isTimeoutError('Session not found'), false);
});

test('computeRetryDelayMs keeps normal interval and backs off gently on failures', () => {
  assert.equal(computeRetryDelayMs(0, 3), 0);
  assert.equal(computeRetryDelayMs(2000, 0), 2000);
  assert.equal(computeRetryDelayMs(2000, 1), 3000);
  assert.equal(computeRetryDelayMs(2000, 2), 4500);
  assert.equal(computeRetryDelayMs(2000, 5), 10000);
  assert.equal(computeRetryDelayMs(2000, 20), 10000);
  assert.equal(computeRetryDelayMs(15000, 3), 15000);
});

test('describeMonitoringError produces actionable Indonesian messages', () => {
  assert.match(describeMonitoringError('Session not found'), /terputus.*Coba Lagi/i);
  assert.match(describeMonitoringError('Perintah timeout setelah 15 detik'), /lambat merespons/i);
  assert.match(describeMonitoringError('Unexpected parse failure'), /Gagal mengambil metrik server/);
});
