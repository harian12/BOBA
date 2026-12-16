import { test } from 'node:test';
import assert from 'node:assert/strict';
import type { AiChatMessage, AiThreadCompaction } from '../app/types/index.ts';
import {
  DEFAULT_AUTO_COMPACT_TOKENS,
  MIN_AUTO_COMPACT_TOKENS,
  MAX_AUTO_COMPACT_TOKENS,
  MAX_TRANSCRIPT_CHARS,
  normalizeAutoCompactTokens,
  estimateTokens,
  estimateMessagesTokens,
  formatTokenCount,
  buildContextMessagesForLlm,
  selectCompactionBoundary,
  buildCompactionTranscript,
  shouldAutoCompact,
  findCompactionDividerMessageId,
  buildFallbackCompactionSummary,
} from '../app/utils/aiCompaction.ts';

function msg(
  id: string,
  role: AiChatMessage['role'],
  content: string,
  extra: Partial<AiChatMessage> = {}
): AiChatMessage {
  return {
    id,
    role,
    content,
    createdAt: 1000,
    ...extra,
  };
}

test('normalizeAutoCompactTokens handles defaults, zero, invalid inputs, and clamping', () => {
  assert.equal(DEFAULT_AUTO_COMPACT_TOKENS, 24000);
  assert.equal(normalizeAutoCompactTokens(null), DEFAULT_AUTO_COMPACT_TOKENS);
  assert.equal(normalizeAutoCompactTokens(undefined), DEFAULT_AUTO_COMPACT_TOKENS);
  assert.equal(normalizeAutoCompactTokens(''), DEFAULT_AUTO_COMPACT_TOKENS);
  assert.equal(normalizeAutoCompactTokens(Number.NaN), DEFAULT_AUTO_COMPACT_TOKENS);
  assert.equal(normalizeAutoCompactTokens(-100), DEFAULT_AUTO_COMPACT_TOKENS);
  assert.equal(normalizeAutoCompactTokens(0), 0);
  assert.equal(normalizeAutoCompactTokens('0'), 0);
  assert.equal(normalizeAutoCompactTokens(1000), MIN_AUTO_COMPACT_TOKENS);
  assert.equal(normalizeAutoCompactTokens(999999), MAX_AUTO_COMPACT_TOKENS);
  assert.equal(normalizeAutoCompactTokens(32000.8), 32000);
});

test('estimateTokens, estimateMessagesTokens, and formatTokenCount compute expected values', () => {
  assert.equal(estimateTokens(''), 0);
  assert.equal(estimateTokens('abcd'), 1);
  assert.equal(estimateTokens('abcde'), 2);

  const msgs: AiChatMessage[] = [
    msg('1', 'user', '12345678'),
    msg('2', 'assistant', '1234', {
      toolCalls: [{ id: 'tc1', name: 'exec_command', args: { command: 'ls -la' }, status: 'completed' }],
    }),
  ];
  assert.ok(estimateMessagesTokens(msgs) > 10);

  assert.equal(formatTokenCount(0), '0');
  assert.equal(formatTokenCount(850), '850');
  assert.equal(formatTokenCount(12000), '12.0k');
  assert.equal(formatTokenCount(24500), '24.5k');
});

test('buildContextMessagesForLlm handles missing compaction and unknown boundary', () => {
  const msgs = [msg('m1', 'user', 'hi'), msg('m2', 'assistant', 'hello')];
  assert.deepEqual(buildContextMessagesForLlm(msgs, null), msgs);

  const missingBoundary: AiThreadCompaction = {
    summary: 'ringkasan',
    compactedUpToMessageId: 'nonexistent',
    compactedMessageCount: 2,
    tokensBefore: 100,
    tokensAfter: 20,
    compactedAt: 2000,
  };
  assert.deepEqual(buildContextMessagesForLlm(msgs, missingBoundary), msgs);
});

test('buildContextMessagesForLlm inserts ack before trailing user message (Case A)', () => {
  const msgs = [
    msg('m1', 'user', 'cek nginx'),
    msg('m2', 'assistant', 'ok'),
    msg('m3', 'user', 'lanjut cek ssl'),
  ];
  const comp: AiThreadCompaction = {
    summary: 'Nginx aktif.',
    compactedUpToMessageId: 'm2',
    compactedMessageCount: 2,
    tokensBefore: 200,
    tokensAfter: 40,
    compactedAt: 5000,
  };

  const result = buildContextMessagesForLlm(msgs, comp, 'id');
  assert.equal(result.length, 3);
  assert.equal(result[0]?.role, 'user');
  assert.ok(result[0]?.content.includes('Nginx aktif.'));
  assert.equal(result[1]?.role, 'assistant');
  assert.equal(result[2]?.id, 'm3');
});

test('buildContextMessagesForLlm omits ack before assistant toolCall + tool pair and drops orphaned tool (Case B)', () => {
  const msgs = [
    msg('m1', 'user', 'cek disk'),
    msg('m2', 'assistant', 'cek dulu', {
      toolCalls: [{ id: 'tc1', name: 'exec_command', args: { command: 'df -h' }, status: 'completed' }],
    }),
    msg('m3', 'tool', 'Filesystem /dev/sda1 50%', { toolCallId: 'tc1' }),
    msg('m4', 'assistant', 'sekarang cek memory', {
      toolCalls: [{ id: 'tc2', name: 'exec_command', args: { command: 'free -m' }, status: 'completed' }],
    }),
    msg('m5', 'tool', 'Mem: 4096 total', { toolCallId: 'tc2' }),
  ];

  const compAfterM3: AiThreadCompaction = {
    summary: 'Disk aman 50%.',
    compactedUpToMessageId: 'm3',
    compactedMessageCount: 3,
    tokensBefore: 300,
    tokensAfter: 50,
    compactedAt: 5000,
  };
  const resB = buildContextMessagesForLlm(msgs, compAfterM3, 'en');
  assert.equal(resB.length, 3);
  assert.equal(resB[0]?.role, 'user');
  assert.equal(resB[1]?.id, 'm4');
  assert.equal(resB[2]?.id, 'm5');

  // If boundary pointed at m2, m3 is an orphaned tool message and must be dropped
  const compAfterM2: AiThreadCompaction = {
    ...compAfterM3,
    compactedUpToMessageId: 'm2',
  };
  const resOrphan = buildContextMessagesForLlm(msgs, compAfterM2, 'en');
  assert.equal(resOrphan.some(m => m.id === 'm3'), false);
  assert.equal(resOrphan[1]?.id, 'm4');
});

test('selectCompactionBoundary keeps active or unanswered tool exchange intact', () => {
  const idleMsgs = [
    msg('m1', 'user', 'halo'),
    msg('m2', 'assistant', 'hai'),
  ];
  const idle = selectCompactionBoundary(idleMsgs);
  assert.equal(idle.toCompact.length, 2);
  assert.equal(idle.boundaryMessage?.id, 'm2');
  assert.equal(idle.keptTail.length, 0);

  const trailingToolMsgs = [
    msg('m1', 'user', 'cek port'),
    msg('m2', 'assistant', 'oke', {
      toolCalls: [{ id: 'tc1', name: 'exec_command', args: { command: 'ss -tulpn' }, status: 'completed' }],
    }),
    msg('m3', 'tool', 'LISTEN 0 128 *:80', { toolCallId: 'tc1' }),
  ];
  const kept = selectCompactionBoundary(trailingToolMsgs);
  assert.equal(kept.toCompact.length, 1);
  assert.equal(kept.boundaryMessage?.id, 'm1');
  assert.deepEqual(kept.keptTail.map(m => m.id), ['m2', 'm3']);

  const pendingMsgs = [
    msg('m1', 'user', 'restart nginx'),
    msg('m2', 'assistant', 'konfirmasi dulu', {
      toolCalls: [{ id: 'tc1', name: 'exec_command', args: { command: 'systemctl restart nginx' }, status: 'pending_approval' }],
    }),
  ];
  const pending = selectCompactionBoundary(pendingMsgs);
  assert.equal(pending.toCompact.length, 1);
  assert.deepEqual(pending.keptTail.map(m => m.id), ['m2']);

  const trailingUserMsgs = [
    msg('m1', 'user', 'cek nginx'),
    msg('m2', 'assistant', 'nginx aktif'),
    msg('m3', 'user', 'sekarang cek disk'),
  ];
  const trailingUser = selectCompactionBoundary(trailingUserMsgs);
  assert.deepEqual(trailingUser.toCompact.map(m => m.id), ['m1', 'm2']);
  assert.equal(trailingUser.boundaryMessage?.id, 'm2');
  assert.deepEqual(trailingUser.keptTail.map(m => m.id), ['m3']);

  const llmContext = buildContextMessagesForLlm(
    trailingUserMsgs,
    {
      summary: 'Nginx aktif.',
      compactedUpToMessageId: trailingUser.boundaryMessage!.id,
      compactedMessageCount: trailingUser.toCompact.length,
      tokensBefore: 100,
      tokensAfter: 25,
      compactedAt: 2000,
    },
    'id'
  );
  assert.equal(llmContext.length, 3);
  assert.equal(llmContext[0]?.role, 'user');
  assert.equal(llmContext[1]?.role, 'assistant');
  assert.equal(llmContext[2]?.id, 'm3');
});

test('buildCompactionTranscript truncates long tool output and respects MAX_TRANSCRIPT_CHARS', () => {
  const hugeTool = 'A'.repeat(5000);
  const transcript = buildCompactionTranscript([
    msg('m1', 'user', 'cek log'),
    msg('m2', 'tool', hugeTool, { toolCallId: 'tc1' }),
  ]);
  assert.ok(transcript.includes('...[output dipotong]...'));
  assert.ok(transcript.length < 3000);

  const manyMsgs: AiChatMessage[] = [];
  for (let i = 0; i < 40; i++) {
    manyMsgs.push(msg(`u${i}`, 'user', 'X'.repeat(1200)));
  }
  const bigTranscript = buildCompactionTranscript(manyMsgs);
  assert.ok(bigTranscript.length <= MAX_TRANSCRIPT_CHARS);
  assert.ok(bigTranscript.includes('...[bagian tengah dipotong]...'));
});

test('shouldAutoCompact enforces disabled threshold, minimum new messages, and token threshold', () => {
  const msgs: AiChatMessage[] = [];
  for (let i = 0; i < 8; i++) {
    msgs.push(msg(`m${i}`, i % 2 === 0 ? 'user' : 'assistant', 'Z'.repeat(2000)));
  }

  assert.equal(shouldAutoCompact(msgs, null, 0), false);
  assert.equal(shouldAutoCompact(msgs.slice(0, 4), null, 4000), false);
  assert.equal(shouldAutoCompact(msgs, null, 80000), false);
  assert.equal(shouldAutoCompact(msgs, null, 4000), true);
});

test('findCompactionDividerMessageId walks backward from hidden tool message to nearest visible message', () => {
  const raw = [
    msg('u1', 'user', 'cek'),
    msg('a1', 'assistant', 'menjalankan', {
      toolCalls: [{ id: 'tc1', name: 'exec_command', args: {}, status: 'completed' }],
    }),
    msg('t1', 'tool', 'output', { toolCallId: 'tc1' }),
    msg('a2', 'assistant', 'selesai'),
  ];
  const visible = [raw[0]!, raw[1]!, raw[3]!];
  const comp: AiThreadCompaction = {
    summary: 'ok',
    compactedUpToMessageId: 't1',
    compactedMessageCount: 3,
    tokensBefore: 100,
    tokensAfter: 20,
    compactedAt: 1000,
  };

  assert.equal(findCompactionDividerMessageId(raw, visible, comp), 'a1');
  assert.equal(findCompactionDividerMessageId(raw, visible, null), null);
});

test('buildFallbackCompactionSummary preserves prior summary, user requests, and commands', () => {
  const prior: AiThreadCompaction = {
    summary: 'Sebelumnya dicek port 80.',
    compactedUpToMessageId: 'm0',
    compactedMessageCount: 2,
    tokensBefore: 100,
    tokensAfter: 20,
    compactedAt: 1000,
  };
  const msgs = [
    msg('m0', 'assistant', 'lama'),
    msg('m1', 'user', 'cek error nginx'),
    msg('m2', 'assistant', 'Nginx upstream timeout pada 127.0.0.1:3000', {
      toolCalls: [{ id: 'tc1', name: 'exec_command', args: { command: 'tail -n 50 /var/log/nginx/error.log' }, status: 'completed' }],
    }),
  ];
  const summary = buildFallbackCompactionSummary(msgs, prior, 'id');
  assert.ok(summary.includes('Sebelumnya dicek port 80.'));
  assert.ok(summary.includes('cek error nginx'));
  assert.ok(summary.includes('tail -n 50 /var/log/nginx/error.log'));
  assert.ok(summary.includes('Nginx upstream timeout'));
});
