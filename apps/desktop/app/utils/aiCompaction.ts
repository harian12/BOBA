import type { AiChatMessage, AiThreadCompaction } from '../types/index.ts';

export const DEFAULT_AUTO_COMPACT_TOKENS = 24000;
export const AUTO_COMPACT_PRESETS = [0, 12000, 24000, 48000, 80000] as const;
export const MIN_AUTO_COMPACT_TOKENS = 4000;
export const MAX_AUTO_COMPACT_TOKENS = 200000;
export const MIN_MESSAGES_TO_COMPACT = 2;
export const MIN_UNCOMPACTED_FOR_AUTO = 6;
export const MAX_TOOL_SNIPPET_CHARS = 1500;
export const MAX_TRANSCRIPT_CHARS = 36000;

/**
 * Normalize an auto-compact token threshold.
 * `0` disables auto-compact (manual only); positive values are clamped to `[4000, 200000]`.
 */
export function normalizeAutoCompactTokens(raw: unknown): number {
  if (raw === null || raw === undefined || raw === '') {
    return DEFAULT_AUTO_COMPACT_TOKENS;
  }
  const n = Number(raw);
  if (!Number.isFinite(n) || n < 0) {
    return DEFAULT_AUTO_COMPACT_TOKENS;
  }
  const floored = Math.floor(n);
  if (floored === 0) {
    return 0;
  }
  return Math.min(MAX_AUTO_COMPACT_TOKENS, Math.max(MIN_AUTO_COMPACT_TOKENS, floored));
}

/**
 * Rough token estimation (~4 chars per token).
 */
export function estimateTokens(text: string): number {
  return text ? Math.ceil(text.length / 4) : 0;
}

/**
 * Estimate total tokens across a sequence of chat messages, including tool calls.
 */
export function estimateMessagesTokens(messages: ReadonlyArray<AiChatMessage>): number {
  let total = 0;
  for (const m of messages) {
    total += 4 + estimateTokens(m.content || '');
    if (m.toolCalls && m.toolCalls.length > 0) {
      for (const tc of m.toolCalls) {
        total += estimateTokens(tc.name || '');
        const rawArgs = typeof tc.args === 'string' ? tc.args : JSON.stringify(tc.args || {});
        total += estimateTokens(rawArgs);
      }
    }
  }
  return total;
}

/**
 * Format token count for compact UI display (e.g. `420`, `24.0k`).
 */
export function formatTokenCount(tokens: number): string {
  if (tokens < 1000) {
    return String(Math.max(0, Math.round(tokens)));
  }
  return `${(tokens / 1000).toFixed(1)}k`;
}

/**
 * Strip `<think>...</think>` reasoning blocks and dangling think tags.
 */
export function stripReasoningBlocks(text: string): string {
  if (!text) return '';
  return text
    .replace(/<think>[\s\S]*?<\/think>/gi, '')
    .replace(/<think>[\s\S]*$/gi, '')
    .replace(/^[\s\S]*?<\/think>\s*/i, '')
    .replace(/<\/think>/gi, '')
    .trim();
}

/**
 * Build the effective message array sent to the LLM by substituting messages up to
 * `compaction.compactedUpToMessageId` with a structured summary message while preserving
 * strict role alternation and tool-call pairing.
 */
export function buildContextMessagesForLlm(
  messages: ReadonlyArray<AiChatMessage>,
  compaction?: AiThreadCompaction | null,
  aiLanguage: string = 'id'
): AiChatMessage[] {
  if (!compaction || !compaction.summary?.trim()) {
    return [...messages];
  }

  const boundaryIdx = messages.findIndex(m => m.id === compaction.compactedUpToMessageId);
  if (boundaryIdx === -1) {
    return [...messages];
  }

  const remaining = messages.slice(boundaryIdx + 1);
  while (remaining.length > 0 && remaining[0]?.role === 'tool') {
    remaining.shift();
  }

  const prefix = aiLanguage === 'id'
    ? '[Ringkasan Konteks Percakapan Sebelumnya - Hasil Compact]\n'
    : '[Previous Conversation Context Summary - Compacted]\n';

  const summaryMsg: AiChatMessage = {
    id: 'compact_summary_user',
    role: 'user',
    content: `${prefix}${compaction.summary.trim()}`,
    createdAt: compaction.compactedAt,
  };

  if (remaining.length > 0 && remaining[0]?.role === 'user') {
    const ackMsg: AiChatMessage = {
      id: 'compact_summary_ack',
      role: 'assistant',
      content: aiLanguage === 'id'
        ? 'Dipahami. Saya akan melanjutkan berdasarkan ringkasan konteks di atas.'
        : 'Understood. I will continue based on the compacted context summary above.',
      createdAt: compaction.compactedAt + 1,
    };
    return [summaryMsg, ackMsg, ...remaining];
  }

  return [summaryMsg, ...remaining];
}

/**
 * Select a safe compaction boundary that never splits an active or unanswered tool call pair.
 */
export function selectCompactionBoundary(messages: ReadonlyArray<AiChatMessage>): {
  toCompact: AiChatMessage[];
  boundaryMessage: AiChatMessage | null;
  keptTail: AiChatMessage[];
} {
  if (messages.length === 0) {
    return { toCompact: [], boundaryMessage: null, keptTail: [] };
  }

  let cutIndex = messages.length;
  const last = messages[messages.length - 1];
  const prev = messages.length >= 2 ? messages[messages.length - 2] : undefined;

  if (last?.role === 'tool' && prev?.role === 'assistant' && prev.toolCalls?.length) {
    cutIndex = messages.length - 2;
  } else if (
    last?.role === 'assistant' &&
    last.toolCalls?.some(tc => tc.status === 'pending_approval' || tc.status === 'running')
  ) {
    cutIndex = messages.length - 1;
  } else if (last?.role === 'user' && messages.length > 1) {
    cutIndex = messages.length - 1;
  }

  const toCompact = messages.slice(0, cutIndex);
  const keptTail = messages.slice(cutIndex);

  if (toCompact.length > 0 && keptTail[0]?.role === 'tool') {
    while (
      toCompact.length > 0 &&
      toCompact[toCompact.length - 1]?.role === 'assistant' &&
      toCompact[toCompact.length - 1]?.toolCalls?.length
    ) {
      const moved = toCompact.pop()!;
      keptTail.unshift(moved);
    }
  }

  return {
    toCompact,
    boundaryMessage: toCompact[toCompact.length - 1] ?? null,
    keptTail,
  };
}

/**
 * Count messages in `toCompact` that occurred after the previous compaction boundary.
 */
export function countNewUncompactedMessages(
  toCompact: ReadonlyArray<AiChatMessage>,
  existingCompaction?: AiThreadCompaction | null
): number {
  if (!existingCompaction) {
    return toCompact.length;
  }
  const idx = toCompact.findIndex(m => m.id === existingCompaction.compactedUpToMessageId);
  if (idx === -1) {
    return toCompact.length;
  }
  return Math.max(0, toCompact.length - 1 - idx);
}

/**
 * Build a condensed transcript of messages to be summarized, carrying forward any existing summary
 * without re-reading already-compacted turns and truncating verbose tool outputs.
 */
export function buildCompactionTranscript(
  toCompact: ReadonlyArray<AiChatMessage>,
  existingCompaction?: AiThreadCompaction | null,
  aiLanguage: string = 'id'
): string {
  const activeSlice = buildContextMessagesForLlm(toCompact, existingCompaction, aiLanguage);
  const blocks: string[] = [];

  for (const m of activeSlice) {
    if (m.role === 'user') {
      const text = (m.content || '').trim();
      if (text) blocks.push(`[User]\n${text}`);
    } else if (m.role === 'assistant') {
      const parts: string[] = [];
      const cleanText = stripReasoningBlocks(m.content || '');
      if (cleanText) parts.push(cleanText);
      if (m.toolCalls && m.toolCalls.length > 0) {
        for (const tc of m.toolCalls) {
          const rawArgs = typeof tc.args === 'string' ? tc.args : JSON.stringify(tc.args || {});
          parts.push(`[Tool Call: ${tc.name}] args=${rawArgs} status=${tc.status}`);
        }
      }
      if (parts.length > 0) {
        blocks.push(`[Assistant]\n${parts.join('\n')}`);
      }
    } else if (m.role === 'tool') {
      let content = (m.content || '').trim();
      if (content.length > MAX_TOOL_SNIPPET_CHARS) {
        const head = content.slice(0, 900);
        const tail = content.slice(-500);
        content = `${head}\n...[output dipotong]...\n${tail}`;
      }
      blocks.push(`[Tool Output]\n${content || '(kosong)'}`);
    }
  }

  const joined = blocks.join('\n\n');
  if (joined.length <= MAX_TRANSCRIPT_CHARS) {
    return joined;
  }

  const headSize = 6000;
  const tailSize = MAX_TRANSCRIPT_CHARS - 6500;
  return `${joined.slice(0, headSize)}\n\n...[bagian tengah dipotong]...\n\n${joined.slice(-tailSize)}`;
}

/**
 * Build system and user prompts for generating a concise technical handoff summary.
 */
export function buildCompactionPrompt(
  transcript: string,
  aiLanguage: string = 'id',
  focusInstruction?: string
): { systemPrompt: string; userPrompt: string } {
  const focus = focusInstruction?.trim();
  if (aiLanguage === 'id') {
    const systemPrompt = `Anda adalah asisten teknis yang bertugas membuat ringkasan konteks (compaction) untuk sesi AI Server/Database Copilot.
ATURAN KETAT:
- Buat ringkasan teknis yang padat, akurat, dan terstruktur dalam Bahasa Indonesia.
- Pertahankan persis path file, nama service, port, nama database/tabel, pesan error penting, dan key konfigurasi.
- Buang log verbose mentah, basa-basi, dan output panjang yang tidak esensial.
- DILARANG memanggil tool apa pun. Langsung berikan teks ringkasan saja.
- Gunakan format 5 bagian berikut secara ringkas:
1. Tujuan & konteks tugas
2. Fakta server / database / path / service penting
3. Perintah & perubahan konfigurasi/file yang sudah dilakukan
4. Temuan error / kendala & status terakhir
5. Langkah lanjutan yang belum selesai (jika ada)`;

    const focusLine = focus ? `\nFokus khusus yang wajib dipertahankan: ${focus}\n` : '';
    const userPrompt = `Ringkas transkrip percakapan berikut agar hemat token namun seluruh konteks teknis penting tetap terjaga untuk melanjutkan pekerjaan:${focusLine}\n\n${transcript}`;
    return { systemPrompt, userPrompt };
  }

  const systemPrompt = `You are a technical assistant creating a context compaction summary for an AI Server/Database Copilot session.
STRICT RULES:
- Write a dense, accurate, structured technical handoff summary in English.
- Preserve exact file paths, service names, ports, database/table names, key error messages, and config keys.
- Omit raw verbose logs, pleasantries, and redundant output.
- DO NOT call any tools. Output ONLY the summary text.
- Keep it concise using these 5 sections:
1. Goal & task context
2. Key server / database / path / service facts
3. Commands run & file/config changes applied
4. Errors / findings & current state
5. Pending next steps (if any)`;

  const focusLine = focus ? `\nSpecific focus to preserve: ${focus}\n` : '';
  const userPrompt = `Summarize the following conversation transcript to save tokens while preserving all critical technical context:${focusLine}\n\n${transcript}`;
  return { systemPrompt, userPrompt };
}

/**
 * Deterministic local fallback summary when the AI provider is unavailable or fails during compaction.
 */
export function buildFallbackCompactionSummary(
  toCompact: ReadonlyArray<AiChatMessage>,
  existingCompaction?: AiThreadCompaction | null,
  aiLanguage: string = 'id'
): string {
  const isId = aiLanguage === 'id';
  const sections: string[] = [];

  if (existingCompaction?.summary?.trim()) {
    const prev = existingCompaction.summary.trim().slice(0, 1200);
    sections.push(isId ? `### Ringkasan Sebelumnya\n${prev}` : `### Previous Summary\n${prev}`);
  }

  const startIdx = existingCompaction
    ? Math.max(0, toCompact.findIndex(m => m.id === existingCompaction.compactedUpToMessageId) + 1)
    : 0;
  const fresh = toCompact.slice(startIdx);

  const userPrompts = fresh
    .filter(m => m.role === 'user' && m.content?.trim())
    .slice(-4)
    .map(m => `- ${m.content.trim().replace(/\s+/g, ' ').slice(0, 200)}`);

  if (userPrompts.length > 0) {
    sections.push((isId ? '### Permintaan Pengguna\n' : '### User Requests\n') + userPrompts.join('\n'));
  }

  const toolItems: string[] = [];
  for (const m of fresh) {
    if (m.role === 'assistant' && m.toolCalls?.length) {
      for (const tc of m.toolCalls) {
        const cmd = tc.args?.command || tc.args?.query || tc.args?.path || tc.args?.service_name || '';
        const detail = cmd ? `: ${String(cmd).replace(/\s+/g, ' ').slice(0, 120)}` : '';
        toolItems.push(`- ${tc.name}${detail} [${tc.status}]`);
      }
    }
  }
  const recentTools = toolItems.slice(-10);
  if (recentTools.length > 0) {
    sections.push((isId ? '### Perintah / Tool Dijalankan\n' : '### Commands / Tools Executed\n') + recentTools.join('\n'));
  }

  const lastAssistant = [...fresh]
    .reverse()
    .find(m => m.role === 'assistant' && stripReasoningBlocks(m.content || '').length > 0);
  if (lastAssistant) {
    const clean = stripReasoningBlocks(lastAssistant.content || '').slice(0, 600);
    sections.push((isId ? '### Status Terakhir AI\n' : '### Latest AI State\n') + clean);
  }

  if (sections.length === 0) {
    return isId
      ? 'Percakapan sebelumnya telah diringkas untuk menghemat token.'
      : 'Previous conversation was compacted to save tokens.';
  }

  return sections.join('\n\n');
}

/**
 * Determine whether automatic compaction should trigger before the next LLM turn.
 */
export function shouldAutoCompact(
  messages: ReadonlyArray<AiChatMessage>,
  compaction: AiThreadCompaction | null | undefined,
  thresholdTokens: number,
  aiLanguage: string = 'id'
): boolean {
  const threshold = normalizeAutoCompactTokens(thresholdTokens);
  if (threshold === 0) {
    return false;
  }

  const { toCompact } = selectCompactionBoundary(messages);
  if (countNewUncompactedMessages(toCompact, compaction) < MIN_UNCOMPACTED_FOR_AUTO) {
    return false;
  }

  const activeTokens = estimateMessagesTokens(
    buildContextMessagesForLlm(messages, compaction, aiLanguage)
  );
  return activeTokens >= threshold;
}

/**
 * Find the nearest visible message ID at or before the compaction boundary so the UI
 * can place a visual divider even if the boundary message itself is a hidden `tool` message.
 */
export function findCompactionDividerMessageId(
  rawMessages: ReadonlyArray<AiChatMessage>,
  visibleMessages: ReadonlyArray<AiChatMessage>,
  compaction?: AiThreadCompaction | null
): string | null {
  if (!compaction) return null;
  const boundaryIdx = rawMessages.findIndex(m => m.id === compaction.compactedUpToMessageId);
  if (boundaryIdx === -1) return null;

  const visibleIds = new Set(visibleMessages.map(m => m.id));
  for (let i = boundaryIdx; i >= 0; i--) {
    const candidate = rawMessages[i];
    if (candidate && visibleIds.has(candidate.id)) {
      return candidate.id;
    }
  }
  return null;
}
