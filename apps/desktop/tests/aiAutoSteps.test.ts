import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  DEFAULT_MAX_AUTO_STEPS,
  MAX_CUSTOM_AUTO_STEPS,
  normalizeMaxAutoSteps,
  hasReachedAutoStepLimit,
  hasPendingToolResult,
} from '../app/utils/aiAutoSteps.ts';

test('default max auto steps is 50', () => {
  assert.equal(DEFAULT_MAX_AUTO_STEPS, 50);
});

test('normalizeMaxAutoSteps falls back to default on invalid or empty input', () => {
  assert.equal(normalizeMaxAutoSteps(null), DEFAULT_MAX_AUTO_STEPS);
  assert.equal(normalizeMaxAutoSteps(undefined), DEFAULT_MAX_AUTO_STEPS);
  assert.equal(normalizeMaxAutoSteps(''), DEFAULT_MAX_AUTO_STEPS);
  assert.equal(normalizeMaxAutoSteps(Number.NaN), DEFAULT_MAX_AUTO_STEPS);
  assert.equal(normalizeMaxAutoSteps(-1), DEFAULT_MAX_AUTO_STEPS);
  assert.equal(normalizeMaxAutoSteps(-50), DEFAULT_MAX_AUTO_STEPS);
  assert.equal(normalizeMaxAutoSteps('abc'), DEFAULT_MAX_AUTO_STEPS);
});

test('normalizeMaxAutoSteps preserves 0 as unlimited', () => {
  assert.equal(normalizeMaxAutoSteps(0), 0);
  assert.equal(normalizeMaxAutoSteps('0'), 0);
});

test('normalizeMaxAutoSteps floors floats and clamps to MAX_CUSTOM_AUTO_STEPS', () => {
  assert.equal(normalizeMaxAutoSteps(25.9), 25);
  assert.equal(normalizeMaxAutoSteps('30.7'), 30);
  assert.equal(normalizeMaxAutoSteps(0.4), 0);
  assert.equal(normalizeMaxAutoSteps(1), 1);
  assert.equal(normalizeMaxAutoSteps(9999), MAX_CUSTOM_AUTO_STEPS);
  assert.equal(normalizeMaxAutoSteps(MAX_CUSTOM_AUTO_STEPS), MAX_CUSTOM_AUTO_STEPS);
});

test('hasReachedAutoStepLimit returns false when unlimited (0)', () => {
  assert.equal(hasReachedAutoStepLimit(0, 0), false);
  assert.equal(hasReachedAutoStepLimit(15, 0), false);
  assert.equal(hasReachedAutoStepLimit(1000, 0), false);
});

test('hasReachedAutoStepLimit enforces finite limits accurately', () => {
  assert.equal(hasReachedAutoStepLimit(0, 50), false);
  assert.equal(hasReachedAutoStepLimit(49, 50), false);
  assert.equal(hasReachedAutoStepLimit(50, 50), true);
  assert.equal(hasReachedAutoStepLimit(75, 50), true);
});

test('hasPendingToolResult detects unanswered trailing tool messages', () => {
  assert.equal(hasPendingToolResult([]), false);
  assert.equal(hasPendingToolResult([{ role: 'user' }]), false);
  assert.equal(hasPendingToolResult([{ role: 'user' }, { role: 'assistant' }]), false);
  assert.equal(hasPendingToolResult([{ role: 'tool' }, { role: 'assistant' }]), false);
  assert.equal(hasPendingToolResult([{ role: 'assistant' }, { role: 'tool' }]), true);
});
