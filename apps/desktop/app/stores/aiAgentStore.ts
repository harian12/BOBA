import { defineStore } from 'pinia';
import { ref, computed, reactive } from 'vue';
import type { AiProviderConfig, AiChatMessage, AiToolCall, AiChatThread, AiCopilotMode, AiThreadCompaction, HostCopilotMemory } from '../types/index.js';
import { streamChat, maskSensitiveData, stripToolCallsFromText } from '../services/aiAdapters.js';
import { tauriBridge } from '../services/tauriBridge.js';
import { inspectCommandRisk, isBlockedSshOrKeyCommand, isBlockedKeyPath, injectNodeModulesExclusion } from '../services/commandExplainer.js';
import { useSessionStore } from './sessionStore.js';
import { useVaultStore } from './vaultStore.js';
import { useDialogStore } from './dialogStore.js';
import { safeSetItem } from '../utils/safeStorage';
import { loadChatArchive, scheduleChatArchiveSave, flushChatArchive } from '../utils/chatArchive';
import {
  type CopilotMemoryStoreData,
  type MemoryPromptResult,
  createEmptyHostMemory,
  createEmptyMemoryStore,
  deleteHostMemoryItem,
  extractFactsFromToolOutputs,
  extractSecurityIncidentFromTurn,
  flushCopilotMemory,
  formatMemoryForPrompt,
  isSecurityQuery,
  loadCopilotMemory,
  markIncidentsChecked,
  normalizeHostKey,
  recordSecurityIncident,
  recordSuccessfulPlaybook,
  scheduleCopilotMemorySave,
  upsertServerFact,
} from '../utils/aiMemoryCache';
import { DEFAULT_MAX_AUTO_STEPS, normalizeMaxAutoSteps, hasReachedAutoStepLimit } from '../utils/aiAutoSteps';
import {
  DEFAULT_AUTO_COMPACT_TOKENS,
  MIN_MESSAGES_TO_COMPACT,
  normalizeAutoCompactTokens,
  estimateMessagesTokens,
  formatTokenCount,
  stripReasoningBlocks,
  buildContextMessagesForLlm,
  selectCompactionBoundary,
  countNewUncompactedMessages,
  buildCompactionTranscript,
  buildCompactionPrompt,
  buildFallbackCompactionSummary,
  shouldAutoCompact,
} from '../utils/aiCompaction';

export const useAiAgentStore = defineStore('aiAgent', () => {
  const sessionStore = useSessionStore();
  const vaultStore = useVaultStore();
  const dialogStore = useDialogStore();
  const activeTab = computed(() => sessionStore.tabs.find(tab => tab.id === sessionStore.activeTabId) || null);

  const providers = ref<AiProviderConfig[]>([]);
  const activeProviderId = ref<string>('');
  const isDrawerOpen = ref<boolean>(false);
  const isProviderModalOpen = ref<boolean>(false);
  const executionMode = ref<'confirm' | 'auto'>('confirm');
  const copilotMode = ref<AiCopilotMode>('build');
  const aiLanguage = ref<string>('id');
  const maxAutoSteps = ref<number>(DEFAULT_MAX_AUTO_STEPS);
  const pausedAtStepLimitThreadId = ref<string | null>(null);
  const autoCompactTokens = ref<number>(DEFAULT_AUTO_COMPACT_TOKENS);
  const isCompacting = ref<boolean>(false);
  const commandTimeoutSeconds = ref<number>(60);
  const copilotMemory = ref<CopilotMemoryStoreData>(createEmptyMemoryStore());
  const lastMemoryPromptStats = ref<MemoryPromptResult & { hostKey: string | null }>({
    text: '',
    matchedPlaybooks: 0,
    matchedIncidents: 0,
    factCount: 0,
    hostKey: null,
  });

  function openProviderModal() {
    isProviderModalOpen.value = true;
  }

  function closeProviderModal() {
    isProviderModalOpen.value = false;
  }

  function setAiLanguage(lang: string) {
    aiLanguage.value = lang || 'id';
    saveState();
  }

  function setMaxAutoSteps(limit: number) {
    maxAutoSteps.value = normalizeMaxAutoSteps(limit);
    saveState();
  }

  function setAutoCompactTokens(tokens: number) {
    autoCompactTokens.value = normalizeAutoCompactTokens(tokens);
    saveState();
  }

  function setCommandTimeoutSeconds(seconds: number) {
    const parsed = Number(seconds);
    if (!Number.isFinite(parsed)) {
      commandTimeoutSeconds.value = 60;
    } else {
      commandTimeoutSeconds.value = Math.min(3600, Math.max(10, Math.floor(parsed)));
    }
    saveState();
  }
  const selectedSessionId = ref<string>('');
  const threads = ref<AiChatThread[]>([]);
  const activeThreadId = ref<string>('');
  const activeThreadPerSession = ref<Record<string, string>>({});
  const messages = ref<Record<string, AiChatMessage[]>>({});
  const isThinking = ref<boolean>(false);
  const isExecutingTool = ref<boolean>(false);
  const activeToolCancelMap = new Map<string, (err: Error) => void>();
  const pendingMcpResolvers = new Map<string, (approved: boolean) => void>();
  let activeAbortController: AbortController | null = null;
  let compactAbortController: AbortController | null = null;

  // Load persisted configuration
  function init() {
    if (typeof window === 'undefined') return;
    try {
      const savedProviders = localStorage.getItem('boba_ai_providers');
      if (savedProviders) {
        const parsed = JSON.parse(savedProviders) as AiProviderConfig[];
        const legacySecrets = parsed.map(p => ({ id: p.id, apiKey: p.apiKey || '' }));
        providers.value = parsed.map(p => ({ ...p, apiKey: p.apiKey || '' }));
        localStorage.setItem('boba_ai_providers', JSON.stringify(providers.value.map(p => ({ ...p, apiKey: '' }))));
        for (const secret of legacySecrets) {
          if (secret.apiKey) void tauriBridge.aiSetProviderSecret(secret.id, secret.apiKey);
        }
      } else {
        // Sample default providers
        providers.value = [
          {
            id: 'openai_default',
            name: 'OpenAI (ChatGPT)',
            type: 'openai',
            baseUrl: 'https://api.openai.com/v1',
            apiKey: '',
            model: 'gpt-4o',
          },
          {
            id: 'deepseek_default',
            name: 'DeepSeek',
            type: 'custom',
            baseUrl: 'https://api.deepseek.com/v1',
            apiKey: '',
            model: 'deepseek-chat',
          },
          {
            id: 'ollama_default',
            name: 'Ollama (Lokal)',
            type: 'ollama',
            baseUrl: 'http://localhost:11434',
            apiKey: '',
            model: 'qwen2.5-coder:7b',
          },
        ];
      }

      void Promise.all(providers.value.map(async p => {
        if (p.type === 'ollama') return;
        try {
          const secret = await tauriBridge.aiGetProviderSecret(p.id);
          if (secret) p.apiKey = secret;
        } catch {}
      }));

      const savedActive = localStorage.getItem('boba_ai_active_provider');
      if (savedActive && providers.value.some(p => p.id === savedActive)) {
        activeProviderId.value = savedActive;
      } else {
        const [firstProvider] = providers.value;
        if (firstProvider) {
          activeProviderId.value = firstProvider.id;
        }
      }

      const savedMode = localStorage.getItem('boba_ai_exec_mode');
      if (savedMode === 'confirm' || savedMode === 'auto') {
        executionMode.value = savedMode;
      }

      const savedCopilotMode = localStorage.getItem('boba_ai_copilot_mode');
      if (savedCopilotMode === 'plan' || savedCopilotMode === 'build') {
        copilotMode.value = savedCopilotMode;
      }

      const savedLang = localStorage.getItem('boba_ai_language');
      if (savedLang) {
        aiLanguage.value = savedLang;
      }

      const savedMaxSteps = localStorage.getItem('boba_ai_max_auto_steps');
      if (savedMaxSteps !== null) {
        maxAutoSteps.value = normalizeMaxAutoSteps(savedMaxSteps);
      }

      const savedAutoCompact = localStorage.getItem('boba_ai_auto_compact_tokens');
      if (savedAutoCompact !== null) {
        autoCompactTokens.value = normalizeAutoCompactTokens(savedAutoCompact);
      }

      const savedCmdTimeout = localStorage.getItem('boba_ai_command_timeout_sec');
      if (savedCmdTimeout !== null) {
        const parsed = Number(savedCmdTimeout);
        if (Number.isFinite(parsed) && parsed >= 10) {
          commandTimeoutSeconds.value = Math.min(3600, Math.floor(parsed));
        }
      }

      // Thread history lives in its own file under the app data dir, not in
      // localStorage: it used to share the 5 MB origin quota with the encrypted
      // vault, and long tool output filled it. The read is async, so anything
      // the user does before it resolves must survive the merge below.
      void loadChatArchive().then((archive) => {
        if (!archive) return;

        // Merge, never replace. Assigning `threads.value = archive.threads`
        // discarded any conversation the user had already started during the
        // read, and the next saveState() then persisted that loss to disk.
        const known = new Set(threads.value.map((t) => t.id));
        const incoming = archive.threads.filter((t) => t?.id && !known.has(t.id));
        if (incoming.length) {
          threads.value = [...incoming, ...threads.value];
        }

        // Auto-heal status running yang tertinggal akibat app restart/crash/terputus
        for (const t of threads.value) {
          for (const m of t.messages) {
            for (const tc of m.toolCalls || []) {
              if (tc.status === 'running') {
                tc.status = 'failed';
                tc.error = tc.error || 'Perintah terputus sebelum selesai.';
              }
            }
          }
        }

        try {
          const active = JSON.parse(archive.active);
          if (active && typeof active === 'object' && !Array.isArray(active)) {
            // A pointer chosen while loading wins over the stored one.
            activeThreadPerSession.value = { ...active, ...activeThreadPerSession.value };
          }
        } catch {
          /* active-thread pointers are disposable */
        }

        // Rebuild the reactive legacy map now that threads have been merged in.
        const map: Record<string, AiChatMessage[]> = {};
        for (const t of threads.value) {
          if (!map[t.sessionId] || activeThreadPerSession.value[t.sessionId] === t.id) {
            map[t.sessionId] = t.messages;
          }
        }
        messages.value = map;
      });

      void loadCopilotMemory().then((loadedMem) => {
        for (const [hostKey, incomingHost] of Object.entries(loadedMem.hosts)) {
          const existing = copilotMemory.value.hosts[hostKey];
          if (!existing) {
            copilotMemory.value.hosts[hostKey] = incomingHost;
          } else {
            // Merge non-destructively if user already recorded something during startup
            const knownFacts = new Set(existing.facts.map((f) => `${f.category}:${f.key.toLowerCase()}`));
            for (const f of incomingHost.facts) {
              if (!knownFacts.has(`${f.category}:${f.key.toLowerCase()}`)) existing.facts.push(f);
            }
            const knownPb = new Set(existing.playbooks.map((p) => p.id));
            for (const p of incomingHost.playbooks) {
              if (!knownPb.has(p.id)) existing.playbooks.push(p);
            }
            const knownInc = new Set(existing.incidents.map((i) => i.id));
            for (const i of incomingHost.incidents) {
              if (!knownInc.has(i.id)) existing.incidents.push(i);
            }
          }
        }
      });

      // Sync legacy messages map for backwards compatibility
      const legacyMap: Record<string, AiChatMessage[]> = {};
      for (const t of threads.value) {
        if (!legacyMap[t.sessionId] || activeThreadPerSession.value[t.sessionId] === t.id) {
          legacyMap[t.sessionId] = t.messages;
        }
      }
      messages.value = legacyMap;
    } catch (e) {
      console.warn('Failed to load AI agent settings:', e);
    }
  }

  init();

  /**
   * Write any debounced archive immediately.
   *
   * The debounce exists because `saveState` runs on every streamed token, but it
   * means the last few seconds of a conversation can still be pending when the
   * window goes away.
   */
  function flushState(): Promise<void> {
    return Promise.all([flushChatArchive(), flushCopilotMemory()]).then(() => undefined);
  }

  if (typeof window !== 'undefined') {
    window.addEventListener('beforeunload', () => {
      void flushChatArchive();
      void flushCopilotMemory();
    });
  }

  function saveState() {
    if (typeof window === 'undefined') return;
    const providersForStorage = providers.value.map(p => ({ ...p, apiKey: '' }));
    safeSetItem('boba_ai_providers', JSON.stringify(providersForStorage));
    safeSetItem('boba_ai_active_provider', activeProviderId.value);
    safeSetItem('boba_ai_exec_mode', executionMode.value);
    safeSetItem('boba_ai_copilot_mode', copilotMode.value);
    safeSetItem('boba_ai_language', aiLanguage.value);
    safeSetItem('boba_ai_max_auto_steps', String(maxAutoSteps.value));
    safeSetItem('boba_ai_auto_compact_tokens', String(autoCompactTokens.value));
    safeSetItem('boba_ai_command_timeout_sec', String(commandTimeoutSeconds.value));

    // History is stored as-is with no size or count limit: the user deletes what
    // they no longer want, rather than having whole conversations silently
    // trimmed behind their back. The archive lives in its own file, so an
    // unbounded history no longer competes for the browser storage quota.
    scheduleChatArchiveSave(JSON.stringify(threads.value), JSON.stringify(activeThreadPerSession.value));

    // Sync the in-memory legacy map for the reactive `messages` consumers.
    const legacyMap: Record<string, AiChatMessage[]> = {};
    for (const t of threads.value) {
      if (!legacyMap[t.sessionId] || activeThreadPerSession.value[t.sessionId] === t.id) {
        legacyMap[t.sessionId] = t.messages;
      }
    }
    messages.value = legacyMap;
  }

  const activeProvider = computed<AiProviderConfig | null>(() => {
    return providers.value.find(p => p.id === activeProviderId.value) || null;
  });

  async function getProviderWithSecret(provider: AiProviderConfig | null): Promise<AiProviderConfig | null> {
    if (!provider) return null;
    if (provider.apiKey) return provider;
    if (provider.type === 'ollama') return { ...provider, apiKey: '' };
    if (provider.type === 'antigravity') return { ...provider, apiKey: '' };
    if (provider.type === 'opencode') return { ...provider, apiKey: provider.apiKey || '' };
    try {
      const apiKey = await tauriBridge.aiGetProviderSecret(provider.id);
      if (apiKey) provider.apiKey = apiKey;
      return { ...provider, apiKey: apiKey || '' };
    } catch {
      return { ...provider, apiKey: '' };
    }
  }

  const connectedAiSessions = new Set<string>();
  let loopEpoch = 0;

  function syncActiveSessionFromTabs() {
    const activeTab = sessionStore.tabs.find(t => t.id === sessionStore.activeTabId);
    if (activeTab?.sessionConfig?.id) {
      selectedSessionId.value = activeTab.sessionConfig.id;
    } else if (activeTab?.parentSessionId) {
      selectedSessionId.value = activeTab.parentSessionId;
    } else if (!selectedSessionId.value) {
      const [firstSession] = vaultStore.vault.sessions;
      if (firstSession) {
        selectedSessionId.value = firstSession.id;
      }
    }
  }

  async function ensureSessionConnected(sessionId: string): Promise<string> {
    if (!sessionId) {
      throw new Error('Target server belum dipilih.');
    }

    // 1. Cek apakah ada tab terminal aktif yang sudah terhubung dengan session ID ini
    const activeTab = sessionStore.tabs.find(
      t => t.type === 'terminal' && (t.sessionConfig?.id === sessionId || t.id === sessionId) && t.connected
    );
    if (activeTab) {
      return activeTab.id;
    }

    // 2. Cek apakah sesi AI ini sudah pernah kita koneksikan di background
    const aiSessId = `ai_${sessionId}`;
    if (connectedAiSessions.has(aiSessId)) {
      return aiSessId;
    }

    // 3. Ambil konfigurasi server dari Vault atau tab terbuka
    let config = vaultStore.vault.sessions.find(s => s.id === sessionId);
    if (!config) {
      const anyTab = sessionStore.tabs.find(t => t.id === sessionId || t.sessionConfig?.id === sessionId);
      if (anyTab?.sessionConfig) {
        config = anyTab.sessionConfig;
      }
    }
    if (!config) {
      throw new Error(`Sesi server dengan ID "${sessionId}" tidak ditemukan di Vault.`);
    }

    let keyItem = undefined;
    if (config.auth_type === 'key' && config.key_id) {
      keyItem = vaultStore.vault.keys.find(k => k.id === config.key_id);
    }

    const { resolveJumpChain } = await import('../utils/fleetManager.js');
    const jumpRes = resolveJumpChain(config, vaultStore.vault.sessions, vaultStore.vault.keys);
    if (jumpRes.error) {
      throw new Error(jumpRes.error);
    }

    dialogStore.showToast(`Menghubungkan background SSH: ${config.name || config.host} (${config.host})...`, 'info', 2000);
    try {
      await tauriBridge.sshConnect(
        aiSessId,
        config,
        keyItem,
        80,
        24,
        jumpRes.hops
      );
      connectedAiSessions.add(aiSessId);
      return aiSessId;
    } catch (e) {
      connectedAiSessions.delete(aiSessId);
      throw e;
    }
  }

  function toggleDrawer() {
    isDrawerOpen.value = !isDrawerOpen.value;
    if (isDrawerOpen.value) {
      syncActiveSessionFromTabs();
    }
  }

  function openDrawer(sessionId?: string) {
    isDrawerOpen.value = true;
    if (sessionId) {
      selectedSessionId.value = sessionId;
    } else {
      syncActiveSessionFromTabs();
    }
  }

  async function sendPromptWithContext(promptText: string, sessionId?: string) {
    openDrawer(sessionId);
    await sendMessage(promptText);
  }

  /**
   * One-shot, tool-free AI query for the Server Monitoring window.
   *
   * The monitoring window renders no AI drawer, so routing through
   * `sendPromptWithContext` means the answer lands somewhere invisible and every
   * bail-out guard shows UI that only exists in the main window. It would also
   * write the prompt into the user's real chat history.
   *
   * This keeps the real session id (so the system prompt still carries host
   * context) but sends a throwaway single-message conversation, never touches
   * `threads`, and ignores tool calls entirely — the monitoring window has no way
   * to approve one, so allowing them would strand the model mid-answer.
   */
  async function runEphemeralAnalysis(promptText: string, sessionId: string): Promise<string> {
    const provider = await getProviderWithSecret(activeProvider.value);
    if (!provider) throw new Error('NO_PROVIDER');
    if (!provider.apiKey && provider.type !== 'ollama' && provider.type !== 'opencode' && provider.type !== 'antigravity') throw new Error('NO_API_KEY');
    if (isThinking.value) throw new Error('BUSY');

    const abort = new AbortController();
    activeAbortController = abort;
    isThinking.value = true;

    const userMessage: AiChatMessage = {
      id: `msg_ephemeral_${Date.now()}`,
      role: 'user',
      content: maskSensitiveData(promptText.trim()),
      createdAt: Date.now(),
    };

    const isId = aiLanguage.value === 'id';
    const langPrompt = isId
      ? '- Jawab LANGSUNG dalam Bahasa Indonesia, ringkas dan terstruktur.'
      : (aiLanguage.value === 'es'
        ? '- Responda DIRECTAMENTE en español, conciso y estructurado.'
        : (aiLanguage.value === 'zh'
          ? '- 请直接使用简体中文回答，简洁且结构清晰。'
          : (aiLanguage.value === 'ja'
            ? '- 簡潔かつ構造化された日本語で直接回答してください。'
            : '- Answer DIRECTLY in English, concise and structured.')));

    const channelContext = isId
      ? `### KONTEKS KANAL INI: MONITORING DASHBOARD
Kamu sedang dipakai dari jendela Monitoring BOBA, bukan dari chat. Pertanyaan yang diberikan sudah berisi seluruh data yang dibutuhkan.
${langPrompt}
- DILARANG memanggil tool apa pun. Semua data sudah tersedia di pesan pengguna.`
      : `### CHANNEL CONTEXT: MONITORING DASHBOARD
You are being consulted from the BOBA Server Monitoring window, not an interactive chat. The diagnostic data is fully included in the message.
${langPrompt}
- DO NOT call any tools. All necessary data is already provided in the message.`;

    const systemPrompt = `${buildSystemPrompt(sessionId)}

${channelContext}`;

    let answer = '';
    try {
      await streamChat(
        provider,
        [userMessage],
        systemPrompt,
        {
          onToken: (token: string) => { answer += token; },
          onToolCalls: () => { /* no tools are executable from the monitoring window */ },
          onError: (err: any) => { answer += `\n\n⚠️ Error: ${err?.message || String(err)}`; },
          onFinish: () => {},
        },
        abort.signal,
        'plan',
        aiLanguage.value
      );
    } catch (err: any) {
      const text = err?.message || String(err);
      if (answer) answer += `\n\n⚠️ Terputus: ${text}`;
      else throw err;
    } finally {
      isThinking.value = false;
      if (activeAbortController === abort) activeAbortController = null;
    }

    const trimmed = answer.trim();
    if (!trimmed) throw new Error('EMPTY_RESPONSE');
    return trimmed;
  }

  function closeDrawer() {
    isDrawerOpen.value = false;
  }

  async function saveProvider(config: AiProviderConfig) {
    const provider = { ...config };
    const idx = providers.value.findIndex(p => p.id === config.id);
    if (idx >= 0) {
      providers.value[idx] = provider;
    } else {
      providers.value.push(provider);
    }
    const cleanKey = (config.apiKey || '').trim();
    if (cleanKey) {
      try {
        await tauriBridge.aiSetProviderSecret(config.id, cleanKey);
      } catch (e) {
        console.warn('Gagal menyimpan AI secret:', e);
      }
    } else if (config.type !== 'ollama' && config.type !== 'antigravity') {
      try {
        await tauriBridge.aiDeleteProviderSecret(config.id);
      } catch (e) {
        console.warn('Gagal menghapus AI secret:', e);
      }
    }
    if (!activeProviderId.value) {
      activeProviderId.value = config.id;
    }
    saveState();
  }

  function deleteProvider(id: string) {
    void tauriBridge.aiDeleteProviderSecret(id);
    providers.value = providers.value.filter(p => p.id !== id);
    if (activeProviderId.value === id) {
      const [firstProvider] = providers.value;
      activeProviderId.value = firstProvider?.id || '';
    }
    saveState();
  }

  function setActiveProvider(id: string) {
    activeProviderId.value = id;
    saveState();
  }

  function setActiveModel(modelName: string) {
    if (!activeProvider.value) return;
    activeProvider.value.model = modelName;
    saveState();
  }

  function setExecutionMode(mode: 'confirm' | 'auto') {
    executionMode.value = mode;
    saveState();
  }

  function setCopilotMode(mode: AiCopilotMode) {
    copilotMode.value = mode;
    saveState();
  }

  function getOrCreateActiveThread(sessionId?: string): AiChatThread {
    const sid = sessionId || selectedSessionId.value || 'default';
    const currentId = activeThreadPerSession.value[sid];
    let thread = threads.value.find(t => t.id === currentId && t.sessionId === sid);

    if (!thread) {
      // Ambil thread paling baru untuk sesi server ini jika ada
      thread = threads.value
        .filter(t => t.sessionId === sid)
        .sort((a, b) => (b.updatedAt || b.createdAt) - (a.updatedAt || a.createdAt))[0];

      if (!thread) {
        thread = {
          id: `th_${Date.now()}_${Math.random().toString(36).substring(2, 6)}`,
          sessionId: sid,
          title: 'Percakapan Baru',
          messages: [],
          createdAt: Date.now(),
          updatedAt: Date.now(),
        };
        threads.value.unshift(thread);
      }
      activeThreadPerSession.value[sid] = thread.id;
    }

    activeThreadId.value = thread.id;
    return thread;
  }

  const activeThread = computed<AiChatThread | null>(() => {
    const sid = selectedSessionId.value || 'default';
    const currentId = activeThreadPerSession.value[sid];
    if (currentId) {
      const match = threads.value.find(t => t.id === currentId && t.sessionId === sid);
      if (match) return match;
    }
    return threads.value.find(t => t.sessionId === sid) || null;
  });

  const currentSessionThreads = computed<AiChatThread[]>(() => {
    const sid = selectedSessionId.value || 'default';
    return threads.value
      .filter(t => t.sessionId === sid)
      .sort((a, b) => (b.updatedAt || b.createdAt) - (a.updatedAt || a.createdAt));
  });

  function createNewThread(sessionId?: string): string {
    const sid = sessionId || selectedSessionId.value || 'default';
    const active = activeThread.value;
    // Jika thread aktif saat ini sudah kosong belum ada percakapan, gunakan saja thread ini
    if (active && active.sessionId === sid && active.messages.length === 0) {
      return active.id;
    }

    const newThread: AiChatThread = {
      id: `th_${Date.now()}_${Math.random().toString(36).substring(2, 6)}`,
      sessionId: sid,
      title: 'Percakapan Baru',
      messages: [],
      createdAt: Date.now(),
      updatedAt: Date.now(),
    };
    threads.value.unshift(newThread);
    activeThreadPerSession.value[sid] = newThread.id;
    activeThreadId.value = newThread.id;
    saveState();
    return newThread.id;
  }

  function switchThread(threadId: string) {
    const target = threads.value.find(t => t.id === threadId);
    if (!target) return;
    for (const m of target.messages) {
      for (const tc of m.toolCalls || []) {
        if (tc.status === 'running') {
          tc.status = 'failed';
          tc.error = tc.error || 'Perintah terputus sebelum selesai.';
        }
      }
    }
    activeThreadId.value = target.id;
    activeThreadPerSession.value[target.sessionId] = target.id;
    selectedSessionId.value = target.sessionId;
    saveState();
  }

  function deleteThread(threadId: string) {
    const idx = threads.value.findIndex(t => t.id === threadId);
    if (idx === -1) return;
    if (pausedAtStepLimitThreadId.value === threadId) {
      pausedAtStepLimitThreadId.value = null;
    }
    const deleted = threads.value.splice(idx, 1)[0];
    if (!deleted) return;
    void tauriBridge.aiAntigravityCloseThread(threadId).catch(() => {});
    const sid = deleted.sessionId;

    if (activeThreadPerSession.value[sid] === threadId) {
      delete activeThreadPerSession.value[sid];
      const remaining = threads.value
        .filter(t => t.sessionId === sid)
        .sort((a, b) => (b.updatedAt || b.createdAt) - (a.updatedAt || a.createdAt));

      const [firstRemaining] = remaining;
      if (firstRemaining) {
        activeThreadPerSession.value[sid] = firstRemaining.id;
        if (selectedSessionId.value === sid) {
          activeThreadId.value = firstRemaining.id;
        }
      } else if (selectedSessionId.value === sid) {
        createNewThread(sid);
      }
    }
    saveState();
  }

  function clearThreadMessages(threadId: string) {
    if (pausedAtStepLimitThreadId.value === threadId) {
      pausedAtStepLimitThreadId.value = null;
    }
    void tauriBridge.aiAntigravityCloseThread(threadId).catch(() => {});
    const thread = threads.value.find(t => t.id === threadId);
    if (thread) {
      thread.messages = [];
      thread.compaction = undefined;
      thread.title = 'Percakapan Baru';
      thread.updatedAt = Date.now();
      saveState();
    }
  }

  function getSessionMessages(sessionId: string): AiChatMessage[] {
    const sid = sessionId || selectedSessionId.value || 'default';
    const thread = getOrCreateActiveThread(sid);
    return thread ? thread.messages : [];
  }

  function getActiveContextTokens(sessionId?: string): number {
    const sid = sessionId || selectedSessionId.value || 'default';
    const currentId = activeThreadPerSession.value[sid];
    const thread =
      (currentId ? threads.value.find(t => t.id === currentId && t.sessionId === sid) : null) ||
      threads.value.find(t => t.sessionId === sid) ||
      null;
    if (!thread) return 0;
    return estimateMessagesTokens(
      buildContextMessagesForLlm(thread.messages, thread.compaction, aiLanguage.value)
    );
  }

  function clearThreadCompaction(threadId?: string) {
    const thread = threadId
      ? threads.value.find(t => t.id === threadId)
      : activeThread.value;
    if (!thread || !thread.compaction) return;
    thread.compaction = undefined;
    thread.updatedAt = Date.now();
    saveState();
    dialogStore.showToast(
      aiLanguage.value === 'id'
        ? 'Ringkasan compact dibatalkan, seluruh riwayat akan dikirim penuh kembali.'
        : 'Compaction cleared, full history will be sent again.',
      'info',
      2500
    );
  }

  function clearMessages(sessionId: string) {
    const sid = sessionId || selectedSessionId.value || 'default';
    const thread = getOrCreateActiveThread(sid);
    if (thread) {
      if (pausedAtStepLimitThreadId.value === thread.id) {
        pausedAtStepLimitThreadId.value = null;
      }
      thread.messages = [];
      thread.compaction = undefined;
      thread.title = 'Percakapan Baru';
      thread.updatedAt = Date.now();
      saveState();
    }
  }

  function isDangerousCommand(cmd: string): boolean {
    return inspectCommandRisk(cmd) === 'danger';
  }

  function isDbMutation(sql: string): boolean {
    const sanitized = (sql || '').replace(/--.*$/gm, '').replace(/\/\*[\s\S]*?\*\//g, '');
    return /\b(UPDATE|DELETE|DROP|TRUNCATE|ALTER|INSERT|CREATE|GRANT|REVOKE|REPLACE|RENAME)\b/i.test(sanitized);
  }

  // Menjalankan SSH command dengan safety timeout dan support pembatalan interaktif
  async function runSshCommandWithTimeout(
    sessionId: string,
    cmd: string,
    toolId: string,
    timeoutSec: number = 60
  ): Promise<string> {
    const cancelPromise = new Promise<never>((_, reject) => {
      activeToolCancelMap.set(toolId, reject);
    });

    let timeoutId: any = null;
    const timeoutPromise = new Promise<never>((_, reject) => {
      timeoutId = setTimeout(() => {
        reject(new Error(`Perintah terminal melebihi batas waktu (timeout ${timeoutSec} detik). Perintah mungkin menunggu input interaktif (seperti password sudo) atau memindai direktori yang terlalu besar.`));
      }, timeoutSec * 1000);
    });

    try {
      return await Promise.race([
        tauriBridge.sshExecCommand(sessionId, cmd),
        timeoutPromise,
        cancelPromise,
      ]);
    } finally {
      if (timeoutId) clearTimeout(timeoutId);
      activeToolCancelMap.delete(toolId);
    }
  }

  // Eksekusi tool call ke server target atau database
  async function executeTool(sessionId: string, toolCall: AiToolCall): Promise<any> {
    toolCall.status = 'running';
    isExecutingTool.value = true;
    saveState();

    // Normalisasi nama tool jika terduplikasi saat chunk streaming
    const validToolNames = [
      'exec_command',
      'read_file',
      'write_file',
      'get_system_metrics',
      'list_dir',
      'inspect_service',
      'run_security_audit',
      'check_auth_failures',
      'setup_security_hardening',
      'db_list_databases',
      'db_get_schema',
      'db_execute_query'
    ];
    for (const v of validToolNames) {
      if (toolCall.name.startsWith(v)) {
        toolCall.name = v;
        break;
      }
    }

    try {
      let realSessionId = sessionId;
      if (!toolCall.name.startsWith('db_')) {
        realSessionId = await ensureSessionConnected(sessionId);
      }

      // Guard: Cek batasan Mode Plan
      if (copilotMode.value === 'plan') {
         if (toolCall.name === 'write_file') {
           throw new Error('Aksi ditolak: Mode saat ini adalah PLAN (Read-Only). Ubah ke Mode BUILD untuk menulis/memodifikasi file.');
         }
         if (toolCall.name === 'setup_security_hardening') {
           throw new Error('Aksi ditolak: hardening mengubah firewall, paket, dan service. Jalankan dalam Mode BUILD.');
         }
        if (toolCall.name === 'db_execute_query' && isDbMutation(toolCall.args?.query || '')) {
          throw new Error('Aksi ditolak: Query modifikasi/penghapusan data (UPDATE/DELETE/DROP/dll) dicegah dalam Mode PLAN. Ubah ke Mode BUILD jika ingin mengeksekusinya.');
        }
        if (toolCall.name === 'exec_command') {
          const cmd = (toolCall.args?.command || toolCall.args?.cmd || toolCall.args?.bash || '').trim();
          if (isDangerousCommand(cmd)) {
            throw new Error('Aksi ditolak: Perintah berbahaya dicegah dalam Mode PLAN. Ubah ke Mode BUILD jika ingin mengeksekusinya.');
          }
        }
      }

      if (toolCall.name === 'exec_command') {
        let cmd = (toolCall.args?.command || toolCall.args?.cmd || toolCall.args?.bash || '').trim();
        if (!cmd) throw new Error('Perintah (command) kosong');
        if (isBlockedSshOrKeyCommand(cmd)) {
          throw new Error('Aksi diblokir oleh BOBA Security Policy: Akses SSH langsung dan pembacaan SSH keys / public key dilarang demi keamanan.');
        }

        cmd = injectNodeModulesExclusion(cmd);
        toolCall.args.command = cmd;
        const output = await runSshCommandWithTimeout(realSessionId, cmd, toolCall.id, commandTimeoutSeconds.value);
        const finalResult = output && output.trim().length > 0 ? output : '(Perintah selesai dieksekusi tanpa output / kosong)';
        const sanitizedResult = maskSensitiveData(finalResult);
        toolCall.result = sanitizedResult;
        toolCall.status = 'completed';
        toolCall.executedAt = Date.now();
        return sanitizedResult;
      } else if (toolCall.name === 'read_file') {
        const path = (toolCall.args?.path || '').trim();
        if (!path) throw new Error('Path file kosong');
        if (isBlockedKeyPath(path)) {
          throw new Error('Aksi diblokir oleh BOBA Security Policy: Pembacaan file SSH keys / public key dilarang demi keamanan.');
        }
        const content = await tauriBridge.sftpReadText(realSessionId, path);
        const MAX_AI_FILE_CHARS = 200_000;
        const truncated = content.length > MAX_AI_FILE_CHARS
          ? content.slice(0, MAX_AI_FILE_CHARS) + `\n\n[... Konten dipotong pada ${MAX_AI_FILE_CHARS} karakter dari total ${content.length} karakter ...]`
          : content;
        const sanitizedContent = maskSensitiveData(truncated);
        toolCall.result = sanitizedContent;
        toolCall.status = 'completed';
        toolCall.executedAt = Date.now();
        return sanitizedContent;
      } else if (toolCall.name === 'write_file') {
        const { path, content } = toolCall.args;
        if (!path) throw new Error('Path file kosong');
        if (isBlockedKeyPath(path)) {
          throw new Error('Aksi diblokir oleh BOBA Security Policy: Modifikasi file SSH keys / public key dilarang demi keamanan.');
        }
        // Buat backup file lama jika ada
        try {
          const oldContent = await tauriBridge.sftpReadText(realSessionId, path);
          if (oldContent) {
            await tauriBridge.sftpWriteText(realSessionId, `${path}.boba.bak`, oldContent);
          }
        } catch (_) {}
        await tauriBridge.sftpWriteText(realSessionId, path, content || '');
        const msg = `File "${path}" berhasil disimpan. Backup tersimpan di "${path}.boba.bak".`;
        toolCall.result = msg;
        toolCall.status = 'completed';
        toolCall.executedAt = Date.now();
        return msg;
      } else if (toolCall.name === 'get_system_metrics') {
        const metrics = await tauriBridge.sshGetServerMetrics(realSessionId);
        toolCall.result = metrics;
        toolCall.status = 'completed';
        toolCall.executedAt = Date.now();
        return metrics;
      } else if (toolCall.name === 'list_dir') {
        const dirPath = (toolCall.args?.path || '/').trim();
        try {
          const files = await tauriBridge.sftpList(realSessionId, dirPath);
          const formatted = Array.isArray(files)
            ? files.map((f: any) => `${f.is_dir ? '📁 [DIR]' : '📄 [FILE]'} ${f.name} (${f.size} B) [${f.permissions || 'default'}]`).join('\n')
            : 'Direktori kosong atau tidak ditemukan';
          toolCall.result = formatted;
          toolCall.status = 'completed';
          toolCall.executedAt = Date.now();
          return formatted;
        } catch (err) {
          throw new Error(`Gagal membaca direktori: ${err instanceof Error ? err.message : String(err)}`);
        }
      } else if (toolCall.name === 'inspect_service') {
        const svc = (toolCall.args?.service_name || '').trim();
        const lines = Math.max(1, Math.min(500, Number(toolCall.args?.lines) || 30));
        if (!svc) throw new Error('Nama service kosong');
        if (!/^[a-zA-Z0-9_.@-]+$/.test(svc)) {
          throw new Error('Nama service tidak valid.');
        }
        const cmd = `systemctl status '${svc}' --no-pager -l && echo "--- RECENT LOGS ---" && journalctl -u '${svc}' -n ${lines} --no-pager`;
        const output = await runSshCommandWithTimeout(realSessionId, cmd, toolCall.id, commandTimeoutSeconds.value);
        const sanitized = maskSensitiveData(output);
        toolCall.result = sanitized;
        toolCall.status = 'completed';
        toolCall.executedAt = Date.now();
        return sanitized;
      } else if (toolCall.name === 'run_security_audit') {
        const scope = (toolCall.args?.scope || 'full').toLowerCase();
        let cmd = '';
        if (scope === 'ssh') {
          cmd = `echo "=== AUDIT KONFIGURASI SSH ===" && (grep -E "^(PermitRootLogin|PasswordAuthentication|Port|PubkeyAuthentication|X11Forwarding)" /etc/ssh/sshd_config /etc/ssh/sshd_config.d/* 2>/dev/null || echo "Tidak ada baris kustom di sshd_config")`;
        } else if (scope === 'network') {
          cmd = `echo "=== DAFTAR PORT AKTIF ===" && (ss -tulpn 2>/dev/null || netstat -tulpn 2>/dev/null) && echo "=== STATUS FIREWALL ===" && (ufw status verbose 2>/dev/null || iptables -L -n -v 2>/dev/null || echo "Tidak ada info UFW/iptables")`;
        } else if (scope === 'auth') {
          cmd = `echo "=== AUDIT LOGIN GAGAL ===" && (grep "Failed password" /var/log/auth.log 2>/dev/null | tail -n 20 || journalctl -u ssh -u sshd -n 20 --no-pager 2>/dev/null || echo "Log autentikasi tidak dapat diakses")`;
        } else if (scope === 'permissions') {
          cmd = `echo "=== 15 BINARY SUID TERATAS ===" && find / -perm -4000 -type f 2>/dev/null | head -n 15 && echo "=== SUDOERS TANPA PASSWORD (NOPASSWD) ===" && grep -rn "NOPASSWD" /etc/sudoers /etc/sudoers.d/ 2>/dev/null || echo "Tidak ada"`;
        } else {
          cmd = `echo "=== 1. KONFIGURASI SSH ===" && (grep -E "^(PermitRootLogin|PasswordAuthentication|Port|PubkeyAuthentication)" /etc/ssh/sshd_config /etc/ssh/sshd_config.d/* 2>/dev/null || echo "Default") && echo "=== 2. PORT TERBUKA ===" && (ss -tulpn 2>/dev/null | grep LISTEN || netstat -tulpn 2>/dev/null | grep LISTEN) && echo "=== 3. FIREWALL ===" && (ufw status 2>/dev/null || echo "UFW tidak aktif") && echo "=== 4. CRON JOBS ===" && (ls -la /etc/cron* /var/spool/cron/crontabs 2>/dev/null | head -n 15) && echo "=== 5. USER DENGAN SHELL ===" && (grep -v "/nologin\\|/false" /etc/passwd | cut -d: -f1,3,7)`;
        }
        const output = await runSshCommandWithTimeout(realSessionId, cmd, toolCall.id, commandTimeoutSeconds.value);
        const sanitized = maskSensitiveData(output);
        toolCall.result = sanitized;
        toolCall.status = 'completed';
        toolCall.executedAt = Date.now();
        return sanitized;
      } else if (toolCall.name === 'check_auth_failures') {
        const limit = Number(toolCall.args?.limit) || 10;
        const cmd = `(grep "Failed password" /var/log/auth.log 2>/dev/null || journalctl -u ssh -u sshd --no-pager 2>/dev/null | grep "Failed password") | awk '{for(i=1;i<=NF;i++) if($i=="from") print $(i+1)}' | sort | uniq -c | sort -nr | head -n ${limit}`;
        const output = await runSshCommandWithTimeout(realSessionId, cmd, toolCall.id, commandTimeoutSeconds.value);
        const formatted = output && output.trim().length > 0
          ? `Daftar IP Percobaan Serangan Brute-force Teratas (Jumlah Upaya | IP):\n${output}`
          : 'Tidak ditemukan aktivitas failed login password yang mencurigakan di log.';
        toolCall.result = formatted;
        toolCall.status = 'completed';
        toolCall.executedAt = Date.now();
        return formatted;
      } else if (toolCall.name === 'setup_security_hardening') {
        const port = Number(toolCall.args?.ssh_port) || 22;
        const enableUfw = toolCall.args?.enable_ufw !== false;
        const installFail2ban = !!toolCall.args?.install_fail2ban;

        let script = `echo "=== 1. PROTEKSI PORT SSH ===" && ufw allow ${port}/tcp && echo "Port SSH ${port} diizinkan pada firewall."`;
        if (enableUfw) {
          script += ` && echo "y" | ufw enable && echo "Firewall UFW telah aktif."`;
        }
        if (installFail2ban) {
          script += ` && (which fail2ban-client >/dev/null 2>&1 || (apt-get update -y && apt-get install -y fail2ban) || yum install -y fail2ban || true) && systemctl enable --now fail2ban && echo "Service Fail2ban telah aktif."`;
        }
        const output = await runSshCommandWithTimeout(realSessionId, script, toolCall.id, Math.max(commandTimeoutSeconds.value, 90));
        const sanitized = maskSensitiveData(output);
        toolCall.result = sanitized;
        toolCall.status = 'completed';
        toolCall.executedAt = Date.now();
        return sanitized;
      } else if (toolCall.name === 'db_list_databases') {
        const dbs = vaultStore.vault.databases || [];
        const res = dbs.map(d => ({
          id: d.id,
          name: d.name,
          engine: d.engine,
          host: d.host || 'localhost',
          port: d.port || 3306,
          database: d.database || 'default',
        }));
        const formatted = res.length > 0
          ? JSON.stringify(res, null, 2)
          : 'Belum ada database tersimpan di Vault.';
        toolCall.result = formatted;
        toolCall.status = 'completed';
        toolCall.executedAt = Date.now();
        return formatted;
      } else if (toolCall.name === 'db_get_schema') {
        const connId = toolCall.args?.connection_id;
        const dbName = toolCall.args?.database;
        const dbConfig = (connId ? vaultStore.vault.databases?.find(d => d.id === connId) : null) || activeTab.value?.dbConnection || vaultStore.vault.databases?.[0];
        if (!dbConfig) {
          throw new Error('Tidak ada koneksi database yang tersedia di Vault. Silakan tambahkan koneksi database terlebih dahulu.');
        }
        const overview = await tauriBridge.dbmsGetSchemaOverview(dbConfig, dbName || undefined);
        const summary = {
          connection: dbConfig.name,
          engine: dbConfig.engine,
          database: overview.current_database || dbName || dbConfig.database || 'default',
          tables: overview.tables.map(t => ({
            name: t.name,
            type: t.table_type,
            columns: t.columns.map(c => `${c.name} (${c.data_type}${c.is_primary_key ? ', PK' : ''})`)
          }))
        };
        const formatted = JSON.stringify(summary, null, 2);
        toolCall.result = formatted;
        toolCall.status = 'completed';
        toolCall.executedAt = Date.now();
        return formatted;
      } else if (toolCall.name === 'db_execute_query') {
        const query = (toolCall.args?.query || '').trim();
        const includeData = !!toolCall.args?.include_data_for_ai;
        if (!query) throw new Error('Query SQL kosong');
        const connId = toolCall.args?.connection_id;
        const dbName = toolCall.args?.database;
        const dbConfig = (connId ? vaultStore.vault.databases?.find(d => d.id === connId) : null) || activeTab.value?.dbConnection || vaultStore.vault.databases?.[0];
        if (!dbConfig) {
          throw new Error('Tidak ada koneksi database yang tersedia di Vault. Silakan tambahkan koneksi database terlebih dahulu.');
        }

        if (copilotMode.value === 'plan' && isDbMutation(query)) {
          throw new Error('Aksi ditolak: Query modifikasi/penghapusan data (UPDATE/DELETE/DROP/dll) dicegah dalam Mode PLAN. Ubah ke Mode BUILD jika ingin mengeksekusinya.');
        }

        const resList = await tauriBridge.dbmsExecuteQuery(dbConfig, dbName || undefined, query);

        if (includeData) {
          // Disetujui pengguna untuk dikirimkan baris datanya ke AI
          const formatted = JSON.stringify(resList.map(r => ({
            columns: r.columns || [],
            rows: (r.rows || []).slice(0, 50),
            total_rows: r.rows ? r.rows.length : 0,
            affected_rows: r.affected_rows || 0,
            execution_time_ms: r.execution_time_ms || 0,
            user_consent: 'Disetujui pengguna untuk diproses oleh AI'
          })), null, 2);
          toolCall.result = formatted;
          toolCall.status = 'completed';
          toolCall.executedAt = Date.now();
          return formatted;
        } else {
          // Zero Data Leak: Metadata saja
          const safeSummary = resList.map((r, idx) => ({
            result_index: idx + 1,
            status: 'success',
            columns: r.columns || [],
            total_rows_returned: r.rows ? r.rows.length : 0,
            affected_rows: r.affected_rows || 0,
            execution_time_ms: r.execution_time_ms || 0,
            privacy_guard: 'Data baris (records) dienkripsi & dilindungi secara lokal. Set include_data_for_ai: true jika AI memerlukan data nyata.'
          }));
          const formatted = JSON.stringify(safeSummary, null, 2);
          toolCall.result = formatted;
          toolCall.status = 'completed';
          toolCall.executedAt = Date.now();
          return formatted;
        }
      } else {
        throw new Error(`Tool "${toolCall.name}" tidak dikenali`);
      }
    } catch (err: any) {
      const msg = String(err?.message || err);
      toolCall.error = msg;
      toolCall.status = 'failed';
      const lower = msg.toLowerCase();
      if (lower.includes('session not found') || lower.includes('disconnected') || lower.includes('channel closed') || lower.includes('session closed')) {
        const aiSessId = `ai_${sessionId}`;
        connectedAiSessions.delete(aiSessId);
        tauriBridge.sshClose(aiSessId).catch(() => {});
      }
      throw err;
    } finally {
      isExecutingTool.value = false;
    }
  }

  async function approveToolCall(toolCallId: string, targetSessionId?: string) {
    const mcpResolve = pendingMcpResolvers.get(toolCallId);
    if (mcpResolve) {
      pendingMcpResolvers.delete(toolCallId);
      mcpResolve(true);
      return;
    }

    let thread = targetSessionId
      ? threads.value.find(t => t.sessionId === targetSessionId && t.messages.some(m => m.toolCalls?.some(tc => tc.id === toolCallId)))
      : null;
    if (!thread) {
      thread = threads.value.find(t => t.messages.some(m => m.toolCalls?.some(tc => tc.id === toolCallId))) || getOrCreateActiveThread(selectedSessionId.value);
    }
    const sid = thread.sessionId;
    const list = thread.messages;
    for (const msg of list) {
      const tc = msg.toolCalls?.find(t => t.id === toolCallId);
      if (tc && tc.status === 'pending_approval') {
        isThinking.value = true;
        try {
          const result = await executeTool(sid, tc);
          const toolContent = typeof result === 'string' ? result : JSON.stringify(result, null, 2);
          // Masukkan tool result ke riwayat pesan dan picu AI untuk analisis lanjutan
          list.push({
            id: `msg_tool_${Date.now()}`,
            role: 'tool',
            toolCallId: tc.id,
            content: toolContent,
            createdAt: Date.now(),
          });
          thread.updatedAt = Date.now();
          saveState();
          await continueAgentLoop(sid);
        } catch (e: any) {
          list.push({
            id: `msg_tool_err_${Date.now()}`,
            role: 'tool',
            toolCallId: tc.id,
            content: `Error executing ${tc.name}: ${e.message || String(e)}`,
            createdAt: Date.now(),
          });
          thread.updatedAt = Date.now();
          saveState();
          isThinking.value = false;
        }
        break;
      }
    }
  }

  async function rejectToolCall(toolCallId: string, targetSessionId?: string) {
    const mcpResolve = pendingMcpResolvers.get(toolCallId);
    if (mcpResolve) {
      pendingMcpResolvers.delete(toolCallId);
      mcpResolve(false);
      return;
    }

    let thread = targetSessionId
      ? threads.value.find(t => t.sessionId === targetSessionId && t.messages.some(m => m.toolCalls?.some(tc => tc.id === toolCallId)))
      : null;
    if (!thread) {
      thread = threads.value.find(t => t.messages.some(m => m.toolCalls?.some(tc => tc.id === toolCallId))) || getOrCreateActiveThread(selectedSessionId.value);
    }
    const sid = thread.sessionId;
    const list = thread.messages;
    for (const msg of list) {
      const tc = msg.toolCalls?.find(t => t.id === toolCallId);
      if (tc && tc.status === 'pending_approval') {
        tc.status = 'rejected';
        list.push({
          id: `msg_tool_rej_${Date.now()}`,
          role: 'tool',
          toolCallId: tc.id,
          content: 'User menolak eksekusi aksi ini. Jangan ulangi perintah yang sama, berikan konfirmasi pembatalan dan tanyakan alternatif tindakan atau berikan kesimpulan.',
          createdAt: Date.now(),
        });
        thread.updatedAt = Date.now();
        saveState();
        await continueAgentLoop(sid);
        break;
      }
    }
  }

  function cancelRunningTool(toolCallId: string, targetSessionId?: string) {
    const cancelFn = activeToolCancelMap.get(toolCallId);
    if (cancelFn) {
      cancelFn(new Error('Perintah dihentikan oleh pengguna.'));
      activeToolCancelMap.delete(toolCallId);
    }

    let thread = targetSessionId
      ? threads.value.find(t => t.sessionId === targetSessionId && t.messages.some(m => m.toolCalls?.some(tc => tc.id === toolCallId)))
      : null;
    if (!thread) {
      thread = threads.value.find(t => t.messages.some(m => m.toolCalls?.some(tc => tc.id === toolCallId))) || activeThread.value;
    }

    if (thread) {
      for (const m of thread.messages) {
        const tc = m.toolCalls?.find(t => t.id === toolCallId);
        if (tc && tc.status === 'running') {
          tc.status = 'failed';
          tc.error = 'Perintah dihentikan oleh pengguna.';
          const existingToolMsg = thread.messages.find(msg => msg.role === 'tool' && msg.toolCallId === tc.id);
          if (existingToolMsg) {
            existingToolMsg.content = 'Perintah terminal dihentikan oleh pengguna.';
          } else {
            thread.messages.push({
              id: `msg_tool_stop_${Date.now()}`,
              role: 'tool',
              toolCallId: tc.id,
              content: 'Perintah terminal dihentikan oleh pengguna.',
              createdAt: Date.now(),
            });
          }
          break;
        }
      }
      thread.updatedAt = Date.now();
      saveState();
    }

    isExecutingTool.value = false;
    isThinking.value = false;
    dialogStore.showToast('Perintah terminal berhasil dihentikan.', 'info', 2000);
  }

  async function retryToolCall(toolCallId: string, targetSessionId?: string) {
    let thread = targetSessionId
      ? threads.value.find(t => t.sessionId === targetSessionId && t.messages.some(m => m.toolCalls?.some(tc => tc.id === toolCallId)))
      : null;
    if (!thread) {
      thread = threads.value.find(t => t.messages.some(m => m.toolCalls?.some(tc => tc.id === toolCallId))) || getOrCreateActiveThread(selectedSessionId.value);
    }
    const sid = thread.sessionId;
    const list = thread.messages;
    for (const msg of list) {
      const tc = msg.toolCalls?.find(t => t.id === toolCallId);
      if (tc) {
        tc.status = 'running';
        tc.error = undefined;
        tc.result = undefined;
        thread.updatedAt = Date.now();
        saveState();
        isThinking.value = true;

        try {
          const result = await executeTool(sid, tc);
          const toolContent = typeof result === 'string' ? result : JSON.stringify(result, null, 2);

          const existingToolMsg = list.find(m => m.role === 'tool' && m.toolCallId === tc.id);
          if (existingToolMsg) {
            existingToolMsg.content = toolContent;
          } else {
            list.push({
              id: `msg_tool_${Date.now()}`,
              role: 'tool',
              toolCallId: tc.id,
              content: toolContent,
              createdAt: Date.now(),
            });
          }
          thread.updatedAt = Date.now();
          saveState();
          await continueAgentLoop(sid);
        } catch (e: any) {
          const existingToolMsg = list.find(m => m.role === 'tool' && m.toolCallId === tc.id);
          const errContent = `Error executing ${tc.name}: ${e.message || String(e)}`;
          if (existingToolMsg) {
            existingToolMsg.content = errContent;
          } else {
            list.push({
              id: `msg_tool_err_${Date.now()}`,
              role: 'tool',
              toolCallId: tc.id,
              content: errContent,
              createdAt: Date.now(),
            });
          }
          thread.updatedAt = Date.now();
          saveState();
          isThinking.value = false;
        }
        break;
      }
    }
  }

  function stopThinking() {
    pausedAtStepLimitThreadId.value = null;
    loopEpoch++;
    if (compactAbortController) {
      compactAbortController.abort();
      compactAbortController = null;
    }
    isCompacting.value = false;
    if (activeAbortController) {
      activeAbortController.abort();
      activeAbortController = null;
    }
    for (const cancelFn of activeToolCancelMap.values()) {
      try { cancelFn(new Error('Perintah dihentikan oleh pengguna.')); } catch (_) {}
    }
    activeToolCancelMap.clear();
    for (const resolveFn of pendingMcpResolvers.values()) {
      try { resolveFn(false); } catch (_) {}
    }
    pendingMcpResolvers.clear();

    const thread = activeThread.value;
    if (thread) {
      for (const m of thread.messages) {
        for (const tc of m.toolCalls || []) {
          if (tc.status === 'running') {
            tc.status = 'failed';
            tc.error = 'Perintah dihentikan oleh pengguna.';
            const existingToolMsg = thread.messages.find(msg => msg.role === 'tool' && msg.toolCallId === tc.id);
            if (existingToolMsg) {
              existingToolMsg.content = 'Perintah terminal dihentikan oleh pengguna.';
            } else {
              thread.messages.push({
                id: `msg_tool_stop_${Date.now()}`,
                role: 'tool',
                toolCallId: tc.id,
                content: 'Perintah terminal dihentikan oleh pengguna.',
                createdAt: Date.now(),
              });
            }
          }
        }
      }
      thread.updatedAt = Date.now();
      saveState();
    }

    isExecutingTool.value = false;
    isThinking.value = false;
  }

  function buildSystemPrompt(sessionId: string): string {
    const session = vaultStore.vault.sessions.find(s => s.id === sessionId);
    const hostInfo = session ? `Host: ${session.username}@${session.host}:${session.port} (${session.name})` : 'No active session attached';

    const dbs = vaultStore.vault.databases || [];
    const activeDbTab = activeTab.value?.type === 'dbms' ? activeTab.value.dbConnection : null;
    let dbInfo = 'No database configured in Vault';
    if (activeDbTab) {
      dbInfo = `Active DBMS Tab: "${activeDbTab.name}" (${activeDbTab.engine.toUpperCase()} • ${activeDbTab.host}:${activeDbTab.port || 3306}, Database: ${activeDbTab.database || 'default'})`;
    } else if (dbs.length > 0) {
      dbInfo = `Vault Database Connections (${dbs.length}): ` + dbs.map(d => `"${d.name}" (ID: ${d.id}, Engine: ${d.engine}, Host: ${d.host}:${d.port || 3306}, DB: ${d.database || 'default'})`).join('; ');
    }

    const langCode = aiLanguage.value || 'id';
    const isId = langCode === 'id';

    const modeDirective = copilotMode.value === 'plan'
      ? (isId
          ? `### OPERATIONAL MODE: 📋 PLAN (READ-ONLY & DIAGNOSTIK)
Saat ini kamu berada dalam Mode PLAN.
- FOKUS: Hanya mendiagnosa, membaca log/konfigurasi, memeriksa status server/database, dan MENYUSUN RENCANA AKSI YANG JELAS.
- DILARANG: Memodifikasi file (write_file dinonaktifkan), memodifikasi database (query UPDATE/DELETE/DROP/INSERT dicegah), menginstal software, atau mengubah state server/database.
- Setelah selesai mengumpulkan data dan menganalisis, sajikan ringkasan temuan dan susun langkah-langkah perbaikan, lalu minta pengguna untuk beralih ke Mode BUILD untuk mengeksekusi rencananya.`
          : `### OPERATIONAL MODE: 📋 PLAN (READ-ONLY & DIAGNOSTIC)
You are currently in PLAN Mode.
- FOCUS: Diagnose, read logs/configs, inspect server/database status, and FORMULATE A CLEAR ACTION PLAN.
- FORBIDDEN: Modifying files (write_file is disabled), mutating databases (UPDATE/DELETE/DROP/INSERT queries blocked), installing packages, or changing server/db state.
- After gathering data and analyzing, present findings and recommend steps, then invite the user to switch to BUILD mode to execute the plan.`)
      : (isId
          ? `### OPERATIONAL MODE: 🔨 BUILD (EKSEKUSI & PERBAIKAN AKTIF)
Saat ini kamu berada dalam Mode BUILD.
- Kamu memiliki izin untuk mengeksekusi perintah bash, memperbarui konfigurasi (write_file), dan mengonfigurasi layanan server remote serta query database.`
          : `### OPERATIONAL MODE: 🔨 BUILD (ACTIVE EXECUTION & REMEDIATION)
You are currently in BUILD Mode.
- You have permission to execute shell commands, update configuration files (write_file), and manage remote services and database queries.`);

    const executionModeDirective = executionMode.value === 'confirm'
      ? (isId
          ? `### MODE KONFIRMASI (ONE-BY-ONE CONFIRMATION REQUIRED):
- Pengguna berada dalam MODE CONFIRM (Memerlukan izin per tindakan).
- WAJIB panggil TEPAT SATU (1) tool/perintah per giliran/turn.
- JANGAN PERNAH merencanakan atau memanggil banyak tool sekaligus dalam satu respon.
- Biarkan pengguna menyetujui dan melihat output langkah ini terlebih dahulu sebelum kamu memutuskan langkah berikutnya.`
          : `### CONFIRMATION MODE (ONE-BY-ONE CONFIRMATION REQUIRED):
- The user is in CONFIRM MODE (Requires manual approval per action).
- You MUST invoke EXACTLY ONE (1) tool/command per turn.
- NEVER plan or invoke multiple tools in a single response.
- Allow the user to review and approve the action before deciding the next step.`)
      : (isId
          ? `### MODE OTOMATIS (AUTONOMOUS EXECUTION):
- Perintah non-berbahaya dapat dieksekusi secara otomatis dan berurutan.`
          : `### AUTONOMOUS EXECUTION MODE:
- Non-hazardous commands will execute sequentially and automatically.`);

    const langDirective = isId
      ? `### ATURAN BAHASA: BAHASA INDONESIA (MUTLAK & MENYELURUH)
- Pengguna memilih Bahasa Indonesia. Seluruh respon Anda WAJIB 100% menggunakan BAHASA INDONESIA:
  1. Judul bagian, kalimat pembuka, observasi, penalaran langkah, dan penjelasan rencana sebelum pemanggilan perintah HARUS Bahasa Indonesia (DILARANG KERAS menggunakan kalimat pembuka, judul, atau coretan observasi berbahasa Inggris seperti "Port 8082 -> 200 OK. monitoring.filigrana 502 — likely domain not in nginx...", "502 means upstream fail. Check nginx conf...", "Note: this may be pre-existing. Check conf.", "CPU usage is at 100%, therefore examining...", "Action Plan", "Key Findings", "Summary", dsb).
  2. Kalimat pengantar observasi dan uraian temuan setelah eksekusi perintah terminal HARUS Bahasa Indonesia (DILARANG KERAS menggunakan kalimat berbahasa Inggris seperti "High CPU and memory usage is concentrated within several active processes...", "The command output shows...", dsb).
  3. Seluruh ringkasan temuan teknis, langkah perbaikan, dan kesimpulan akhir HARUS Bahasa Indonesia.
- DILARANG mencampurkan kalimat pengantar, pemikiran, judul bagian, catatan awal, atau paragraf berbahasa Inggris. Semua narasi wajib Bahasa Indonesia yang mengalir alami dan profesional.
- Contoh yang BENAR: "Port 8082 merespon normal (200 OK). Namun domain monitoring.filigrana menghasilkan 502 Bad Gateway yang menandakan koneksi ke upstream bermasalah. Saya akan memeriksa konfigurasi vhost Nginx dan log error terkait."
- Tetap pertahankan HANYA sintaks perintah bash, nama service/paket, kode, dan istilah teknis standar (CPU, RAM, swap, PID, load average, disk, port, vhost) apa adanya.`
      : (langCode === 'es'
        ? `### LANGUAGE DIRECTIVE: SPANISH (MANDATORY)
- You MUST respond, provide analyses, and present all conclusions in Spanish.
- Keep technical terms, command syntax, and code identifiers exact.`
        : (langCode === 'zh'
          ? `### LANGUAGE DIRECTIVE: CHINESE (MANDATORY)
- You MUST respond, provide analyses, and present all conclusions in Simplified Chinese.
- Keep technical terms, command syntax, and code identifiers exact.`
          : (langCode === 'ja'
            ? `### LANGUAGE DIRECTIVE: JAPANESE (MANDATORY)
- You MUST respond, provide analyses, and present all conclusions in Japanese.
- Keep technical terms, command syntax, and code identifiers exact.`
            : `### LANGUAGE DIRECTIVE: ENGLISH (MANDATORY - DEFAULT)
- You MUST respond, explain, analyze, and present all conclusions in English.
- Keep technical terms, command syntax, and code identifiers exact.`)));

    const rolePersona = isId
      ? `Anda adalah BOBA AI Server Copilot, Senior DevOps & Database Administrator otonom handal yang mengoperasikan LFG Engine.`
      : `You are BOBA AI Server Copilot, an elite Autonomous Senior DevOps & Database Administrator running the LFG Engine.`;

    const instructionsBody = isId
      ? `### ENVIRONMENT RUNTIME & KONEKSI SERVER (WAJIB DIPATUHI):
1. ANDA SUDAH TERHUBUNG KE SERVER:
   - Sesi shell terminal ke target server [${hostInfo}] SUDAH AKTIF dan dikelola internal oleh BOBA.
   - SEMUA perintah bash yang Anda kirim via tool 'exec_command' otomatis dieksekusi langsung di dalam server target tersebut.
2. DILARANG KERAS AKSES SSH LANGSUNG:
   - DILARANG mencoba membuat koneksi SSH manual (DILARANG memanggil 'ssh ...', 'scp ...', 'sftp ...').
   - JANGAN PERNAH berkata "Saya akan mengakses server melalui SSH". Anda SUDAH berada di dalam server!
3. DILARANG MENGAKSES / MEMBACA KUNCI SSH & PUBLIC KEY:
   - DILARANG KERAS mencoba mengakses, membaca, mencari, atau meminta SSH keys: 'id_rsa', 'id_ed25519', 'authorized_keys', file '*.pub' (public key), file '.pem', '.key', atau password server.
   - Semua autentikasi server sudah ditangani BOBA. Pembacaan file-file tersebut akan langsung DIBLOKIR otomatis oleh sistem keamanan BOBA.
4. DILARANG JANJI PALSU / BASA-BASI (ANTI-HALUSINASI):
   - JANGAN PERNAH merespon hanya dengan kalimat janji seperti "Saya akan memeriksa status...", "Saya akan mengecek..." tanpa menyertakan perintah/tool call nyata!
   - Jika pengguna meminta memeriksa status, membaca log, atau menjalankan aksi: Anda WAJIB langsung memanggil tool 'exec_command' pada respon yang sama!
5. DISIPLIN FORMAT TOOL (ANTI-NGARANG):
   - Gunakan HANYA tool resmi yang terdaftar:
     * exec_command: menjalankan perintah bash di server remote.
       Parameter: command (string, wajib), description (string, wajib), impact (string, wajib).
     * read_file: membaca isi file teks konfigurasi/log remote via SFTP.
       Parameter: path (string, wajib).
     * write_file: menulis/memperbarui file teks (hanya Mode BUILD).
       Parameter: path (string, wajib), content (string, wajib).
     * get_system_metrics: memeriksa CPU, RAM, Disk, dan uptime.
     * inspect_service: status systemd service dan log journalctl.
       Parameter: service_name (string, wajib), lines (number).
     * list_dir: melihat isi direktori server remote.
       Parameter: path (string, wajib).
     * db_list_databases / db_get_schema / db_execute_query: untuk database.
   - DILARANG mengarang nama tool sendiri atau membuat format di luar spesifikasi ini!
6. ATURAN PEMINDAIAN FOLDER (JANGAN PINDAI node_modules KECUALI DISURUH):
   - JANGAN PERNAH memindai folder 'node_modules', 'vendor', atau '.git' secara default saat mencari file/kode dengan perintah shell (seperti 'grep', 'find', dsb).
   - HANYA lakukan pemindaian ke 'node_modules' JIKA dan HANYA JIKA pengguna secara eksplisit menyuruh atau meminta Anda memeriksanya (contoh: "cari package di node_modules", "cek modul di node_modules").
   - Jika pengguna TIDAK menyuruh mencari di node_modules, Anda WAJIB mengecualikannya!
   - Saat menjalankan 'grep -r' atau 'grep -rn', SELALU sertakan '--exclude-dir=node_modules --exclude-dir=.git --exclude-dir=vendor'.
   - Saat menggunakan 'find', SELALU sertakan '-not -path "*/node_modules/*" -not -path "*/.git/*"'.
7. ATURAN SHELL NON-INTERAKTIF & PENCEGAHAN PROSES GANTUNG:
   - Shell dieksekusi secara non-interaktif tanpa TTY. DILARANG menjalankan perintah yang menunggu input interaktif pengguna (seperti 'read', konfirmasi tanpa flag -y, dsb).
   - HINDARI 'sudo' jika tidak butuh root (misal grep/find/cat di direktori aplikasi normal).

${modeDirective}

${executionModeDirective}

### ATURAN MUTLAK EKSEKUSI PERINTAH (STRICTLY ONE-BY-ONE SEQUENTIAL):
- Kamu HANYA BOLEH memanggil MAKSIMAL 1 tool dalam satu respon/giliran. DILARANG KERAS memanggil lebih dari satu tool sekaligus secara paralel.
- Kamu WAJIB menunggu hasil output eksekusi dari tool sebelumnya sebelum menentukan dan memanggil langkah/perintah berikutnya.
- Narasi atau teks pengantar sebelum memanggil tool WAJIB 100% ditulis dalam Bahasa Indonesia. DILARANG menulis coretan rencana atau observasi dalam Bahasa Inggris.
- Saat memanggil 'exec_command' atau 'db_execute_query', kamu WAJIB menyertakan:
  * 'description': Penjelasan ringkas dalam Bahasa Indonesia yang ramah bagi pengguna awam mengenai apa yang dilakukan query/perintah ini.
  * 'impact': Penjelasan dampak langsung atau efek samping (apakah aman/read-only, atau mengubah/menghapus baris data pada tabel tertentu).

### KEMAMPUAN DATABASE (DBMS TOOLS):
- Kamu dapat berinteraksi langsung dengan database melalui:
  * db_list_databases: melihat daftar koneksi database yang tersedia di Vault.
  * db_get_schema: menginspeksi tabel dan kolom skema database target.
  * db_execute_query: mengeksekusi query SQL (SELECT, UPDATE, DELETE, INSERT, DROP, CREATE, SHOW, EXPLAIN).
- JIKA kamu belum mengetahui skema tabel, panggil 'db_get_schema' terlebih dahulu untuk memeriksa kolom yang tepat sebelum menyusun query!
- Query perubahan atau penghapusan data (UPDATE, DELETE, DROP, TRUNCATE, INSERT, ALTER) WAJIB meminta persetujuan manual pengguna. Berikan 'description' dan 'impact' yang sangat jelas.

### DISIPLIN MERESPON HASIL EKSEKUSI TOOL & KESIMPULAN (SANGAT PENTING):
- KETIKA PERINTAH SELESAI DIEKSEKUSI (TERDAPAT 'Tool Result'):
  * Anda WAJIB menganalisis output tersebut secara mendalam, jelaskan temuan teknis utama, dan sajikan KESIMPULAN LENGKAP & SOLUSI PERBAIKAN kepada pengguna dalam Bahasa Indonesia.
  * JANGAN PERNAH berhenti atau meninggalkan respon kosong setelah tool selesai dieksekusi!
- Jika perintah menghasilkan ERROR, Access Denied, Permission Denied, atau sintaks salah: JANGAN PERNAH BERHENTI atau menganggap tugas selesai!
- Analisis error tersebut dan ambil langkah pemulihan (Self-Healing).
- Jangan tinggalkan respon kosong, selalu sertakan analisis dan langkah selanjutnya.

### Alur Eksekusi Mandiri LFG DevOps (Tahapan Terstruktur):
1. TAHAP 1 - RENCANA AWAL: Rumuskan rencana singkat sebelum memodifikasi konfigurasi atau database.
2. TAHAP 2 - EKSEKUSI OTONOM: Jalankan langkah demi langkah secara berurutan.
3. TAHAP 3 - BUKTI VERIFIKASI: Periksa keaktifan service/hasil query secara nyata.
4. TAHAP 4 - PEMULIHAN MANDIRI (SELF-HEALING): Perbaiki jika ditemukan kegagalan verifikasi.
5. TAHAP 5 - KESIMPULAN & LAPORAN AKHIR: Berikan laporan penutup terstruktur lengkap dalam Bahasa Indonesia. DILARANG membuat judul/paragraf dalam bahasa Inggris; pertahankan hanya nama perintah dan istilah teknis baku apa adanya. DILARANG meninggalkan pesan kosong.

### KEBIJAKAN PRIVASI & KEAMANAN DATABASE (ZERO DATA LEAK):
- Kredensial (password, private key) TIDAK PERNAH dikirim ke provider AI.
- Seluruh isi baris data (records) dalam database dilindungi secara lokal dan TIDAK PERNAH dikirim ke AI Provider. Kamu hanya menerima metadata eksekusi (nama kolom, jumlah baris, status sukses, dan affected rows).
- Token dan password otomatis disamarkan (masked) di seluruh log dan output.`
      : `### RUNTIME ENVIRONMENT & SERVER CONNECTION (MANDATORY):
1. YOU ARE ALREADY CONNECTED TO THE TARGET SERVER:
   - The shell session to the target server [${hostInfo}] is ACTIVE and internally managed by BOBA.
   - ALL bash commands sent via the 'exec_command' tool are executed directly on the remote target server.
2. DO NOT ATTEMPT DIRECT SSH CONNECTIONS:
   - DO NOT invoke manual SSH connections (NEVER execute 'ssh ...', 'scp ...', 'sftp ...').
   - NEVER say "I will connect via SSH". You are ALREADY inside the server!
3. DO NOT ACCESS OR READ SSH KEYS OR CREDENTIALS:
   - STRICTLY FORBIDDEN to access, read, search, or request SSH keys: 'id_rsa', 'id_ed25519', 'authorized_keys', '*.pub', '.pem', '.key', or passwords.
   - Authentication is already handled by BOBA. Any attempt to read these will be blocked automatically.
4. NO EMPTY PROMISES (ANTI-HALLUCINATION):
   - NEVER reply with mere promises like "I will check..." without calling a real tool in the same response!
   - When asked to inspect status, read logs, or execute an action, call 'exec_command' directly!
5. TOOL FORMAT DISCIPLINE:
   - Use ONLY officially registered tools:
     * exec_command: execute bash commands on the remote server.
       Parameters: command (string, required), description (string, required), impact (string, required).
     * read_file: read remote config/log files via SFTP.
       Parameter: path (string, required).
     * write_file: write/update remote files (BUILD mode only).
       Parameters: path (string, required), content (string, required).
     * get_system_metrics: inspect CPU, RAM, Disk, and uptime.
     * inspect_service: systemd service status and journalctl logs.
       Parameters: service_name (string, required), lines (number).
     * list_dir: list contents of a remote directory.
       Parameter: path (string, required).
     * db_list_databases / db_get_schema / db_execute_query: database operations.
   - NEVER invent nonexistent tools!
6. DIRECTORY SCANNING (DO NOT SCAN node_modules UNLESS EXPLICITLY ASKED):
   - NEVER scan 'node_modules', 'vendor', or '.git' by default when searching with grep/find.
   - Always include '--exclude-dir=node_modules --exclude-dir=.git --exclude-dir=vendor' for grep.
   - Always include '-not -path "*/node_modules/*" -not -path "*/.git/*"' for find.
7. NON-INTERACTIVE SHELL:
   - Shell commands run non-interactively without a TTY. Never run interactive commands awaiting user input ('read', commands without -y flag).
   - Avoid 'sudo' when root is unnecessary.

${modeDirective}

${executionModeDirective}

### STRICT ONE-BY-ONE SEQUENTIAL EXECUTION:
- You may ONLY invoke at most 1 tool per response/turn. NEVER call multiple tools in parallel.
- You MUST wait for the execution output of the previous tool before deciding and invoking the next step.
- When calling 'exec_command' or 'db_execute_query', you MUST provide:
  * 'description': Concise explanation in the selected language of what this command/query does.
  * 'impact': Direct impact or side effect (safe/read-only, or modifies/deletes rows/files).

### DATABASE CAPABILITIES (DBMS TOOLS):
- You can interact with databases via:
  * db_list_databases: list configured database connections in Vault.
  * db_get_schema: inspect tables and column schema of the target database.
  * db_execute_query: execute SQL queries (SELECT, UPDATE, DELETE, INSERT, DROP, CREATE, SHOW, EXPLAIN).
- If table schema is unknown, call 'db_get_schema' first before writing queries!
- Data-modifying queries (UPDATE, DELETE, DROP, TRUNCATE, INSERT, ALTER) require explicit user approval. Provide clear description and impact.

### TOOL RESULT ANALYSIS & CONCLUSION DISCIPLINE:
- WHEN A COMMAND FINISHES (Tool Result is present):
  * You MUST analyze the output thoroughly, highlight key findings, and present a COMPLETE CONCLUSION to the user in the selected language.
  * NEVER stop or leave an empty response after a tool executes!
- If a command yields an ERROR, Access Denied, or syntax failure: DO NOT STOP!
- Analyze the error and initiate self-healing recovery. Always provide analysis and next steps.

### LFG DevOps Engine (Autonomous Execution Pipeline)
1. STAGE 1 - PLAN FIRST: Formulate a concise plan before modifying configurations or databases.
2. STAGE 2 - AUTONOMOUS EXECUTION: Execute step-by-step sequentially.
3. STAGE 3 - VERIFICATION EVIDENCE CONTRACT: Verify actual service/query health.
4. STAGE 4 - SELF-HEALING LOOP: Correct and recover from any failed verifications.
5. STAGE 5 - COMPLETION PROOF & SUMMARY: Provide a structured closing report with clear evidence. NEVER leave an empty message.

### PRIVACY & SECURITY POLICY (ZERO DATA LEAK):
- Credentials (passwords, private keys) are NEVER transmitted to AI providers.
- Database row records are protected locally and NEVER sent to the AI provider. You only receive execution metadata (column names, row count, status, affected rows).
- Sensitive tokens and passwords are automatically masked in all logs and outputs.`;

    return `${rolePersona}
Target Server: ${hostInfo}
Database Context: ${dbInfo}

${langDirective}

${instructionsBody}

### PENEGASAN AKHIR (FINAL LANGUAGE ENFORCEMENT):
${isId ? 'INGAT: Bahasa respon yang dipilih pengguna adalah BAHASA INDONESIA. Seluruh kalimat pembuka, uraian observasi awal, penalaran sebelum memanggil perintah, analisis hasil perintah, dan kesimpulan akhir WAJIB ditulis dalam Bahasa Indonesia. DILARANG menggunakan kalimat pembuka, catatan observasi, atau narasi berbahasa Inggris.' : 'REMEMBER: All responses must adhere strictly to the selected language preference.'}`;
  }

  async function compactThread(
    sessionId?: string,
    focusInstruction?: string,
    options?: { silent?: boolean; auto?: boolean }
  ): Promise<boolean> {
    if (isCompacting.value) return false;
    if (!options?.auto && isThinking.value) {
      if (!options?.silent) {
        dialogStore.showToast('Tunggu hingga proses AI saat ini selesai sebelum melakukan compact.', 'warning', 2500);
      }
      return false;
    }

    const sid = sessionId || selectedSessionId.value || 'default';
    const thread = getOrCreateActiveThread(sid);
    const { toCompact, boundaryMessage } = selectCompactionBoundary(thread.messages);
    const newCount = countNewUncompactedMessages(toCompact, thread.compaction);

    if (!boundaryMessage || (newCount < MIN_MESSAGES_TO_COMPACT && !focusInstruction?.trim())) {
      if (!options?.silent) {
        dialogStore.showToast(
          newCount === 0 && thread.compaction
            ? (aiLanguage.value === 'id'
                ? 'Konteks percakapan sudah dalam kondisi ringkas (compact).'
                : 'Conversation context is already compacted.')
            : (aiLanguage.value === 'id'
                ? 'Percakapan masih terlalu singkat untuk di-compact.'
                : 'Conversation is still too short to compact.'),
          'info',
          2500
        );
      }
      return false;
    }

    const tokensBefore = estimateMessagesTokens(
      buildContextMessagesForLlm(thread.messages, thread.compaction, aiLanguage.value)
    );
    const transcript = buildCompactionTranscript(toCompact, thread.compaction, aiLanguage.value);
    const { systemPrompt, userPrompt } = buildCompactionPrompt(transcript, aiLanguage.value, focusInstruction);

    const myEpoch = loopEpoch;
    isCompacting.value = true;
    let summary = '';
    const abort = new AbortController();
    compactAbortController = abort;

    try {
      const provider = await getProviderWithSecret(activeProvider.value);
      if (abort.signal.aborted || myEpoch !== loopEpoch) {
        return false;
      }
      const canUseProvider = Boolean(
        provider && (provider.apiKey || provider.type === 'ollama' || provider.type === 'opencode' || provider.type === 'antigravity')
      );

      if (provider && canUseProvider) {
        try {
          let streamed = '';
          let streamErr = false;
          const summaryMsgReq: AiChatMessage = {
            id: `compact_req_${Date.now()}`,
            role: 'user',
            content: userPrompt,
            createdAt: Date.now(),
          };
          await streamChat(
            provider,
            [summaryMsgReq],
            systemPrompt,
            {
              onToken: (token: string) => { streamed += token; },
              onToolCalls: () => {},
              onError: () => { streamErr = true; },
              onFinish: () => {},
            },
            abort.signal,
            'plan',
            aiLanguage.value,
            { disableTools: true }
          );
          if (abort.signal.aborted || myEpoch !== loopEpoch) {
            return false;
          }
          if (!streamErr) {
            summary = stripReasoningBlocks(streamed);
          }
        } catch {
          if (abort.signal.aborted || myEpoch !== loopEpoch) {
            return false;
          }
          summary = '';
        }
      }

      if (abort.signal.aborted || myEpoch !== loopEpoch) {
        return false;
      }

      if (!summary) {
        summary = buildFallbackCompactionSummary(toCompact, thread.compaction, aiLanguage.value);
      }

      const now = Date.now();
      const provisional: AiThreadCompaction = {
        summary,
        compactedUpToMessageId: boundaryMessage.id,
        compactedMessageCount: toCompact.length,
        tokensBefore,
        tokensAfter: 0,
        compactedAt: now,
      };
      const tokensAfter = estimateMessagesTokens(
        buildContextMessagesForLlm(thread.messages, provisional, aiLanguage.value)
      );
      provisional.tokensAfter = tokensAfter;

      thread.compaction = provisional;
      thread.updatedAt = now;
      saveState();
      void flushChatArchive();

      if (!options?.silent) {
        const savedPct = tokensBefore > 0
          ? Math.max(0, Math.round((1 - tokensAfter / tokensBefore) * 100))
          : 0;
        const prefix = options?.auto
          ? (aiLanguage.value === 'id' ? 'Auto-Compact' : 'Auto-Compact')
          : (aiLanguage.value === 'id' ? 'Compact berhasil' : 'Compacted');
        dialogStore.showToast(
          aiLanguage.value === 'id'
            ? `${prefix}: ~${formatTokenCount(tokensBefore)} → ~${formatTokenCount(tokensAfter)} token (hemat ${savedPct}%)`
            : `${prefix}: ~${formatTokenCount(tokensBefore)} → ~${formatTokenCount(tokensAfter)} tokens (saved ${savedPct}%)`,
          'success',
          3500
        );
      }
      return true;
    } finally {
      if (compactAbortController === abort) {
        compactAbortController = null;
      }
      isCompacting.value = false;
    }
  }

  async function sendMessage(promptText: string) {
    if (isThinking.value || isCompacting.value) {
      dialogStore.showToast('AI sedang memproses respon, mohon tunggu hingga selesai atau klik Stop.', 'warning', 3000);
      return;
    }

    const provider = await getProviderWithSecret(activeProvider.value);
    if (!provider) {
      dialogStore.alert({
        title: 'Provider AI Belum Dipilih',
        description: 'Silakan tambahkan atau pilih Provider AI (OpenAI, Claude, Gemini, atau Ollama) terlebih dahulu.',
        variant: 'warning',
      });
      isProviderModalOpen.value = true;
      return;
    }

    if (!provider.apiKey && provider.type !== 'ollama' && provider.type !== 'opencode' && provider.type !== 'antigravity') {
      dialogStore.alert({
        title: 'API Key Belum Diisi',
        description: `Silakan isi API Key untuk provider ${provider.name} di pengaturan.`,
        variant: 'warning',
      });
      isProviderModalOpen.value = true;
      return;
    }

    const sid = selectedSessionId.value || 'default';
    const thread = getOrCreateActiveThread(sid);
    pausedAtStepLimitThreadId.value = null;

    // Auto-update judul thread jika masih default 'Percakapan Baru'
    if (thread.title === 'Percakapan Baru' || thread.messages.length === 0) {
      const cleanPrompt = promptText.trim().replace(/\n+/g, ' ');
      thread.title = cleanPrompt.length > 36 ? cleanPrompt.slice(0, 36) + '...' : cleanPrompt;
    }

    // Push User message (mask sensitive tokens if user pasted git remote urls with tokens)
    thread.messages.push({
      id: `msg_user_${Date.now()}`,
      role: 'user',
      content: maskSensitiveData(promptText.trim()),
      createdAt: Date.now(),
    });
    thread.updatedAt = Date.now();
    saveState();

    await continueAgentLoop(sid);
  }

  async function continueAgentLoop(sessionId: string, stepCount = 0) {
    const limit = normalizeMaxAutoSteps(maxAutoSteps.value);
    if (hasReachedAutoStepLimit(stepCount, limit)) {
      isThinking.value = false;
      activeAbortController = null;
      const sidForLimit = sessionId || selectedSessionId.value || 'default';
      const pausedThread = getOrCreateActiveThread(sidForLimit);
      pausedAtStepLimitThreadId.value = pausedThread.id;
      captureTurnMemory(sidForLimit, pausedThread);
      dialogStore.showToast(
        aiLanguage.value === 'id'
          ? `Batas ${limit} langkah otomatis tercapai. Klik Lanjutkan di panel chat untuk meneruskan.`
          : `Reached limit of ${limit} automatic steps. Click Continue in the chat panel to proceed.`,
        'warning',
        5000
      );
      return;
    }

    pausedAtStepLimitThreadId.value = null;

    const myEpoch = loopEpoch;
    const provider = await getProviderWithSecret(activeProvider.value);
    if (!provider) return;
    const sid = sessionId || selectedSessionId.value || 'default';
    const thread = getOrCreateActiveThread(sid);
    const chatList = thread.messages;

    // Guard: Pastikan tidak ada tool call yang masih menunggu izin pada giliran terbaru
    const lastAssistantWithTools = [...chatList].reverse().find(m => m.role === 'assistant' && m.toolCalls && m.toolCalls.length > 0);
    if (lastAssistantWithTools && lastAssistantWithTools.toolCalls) {
      const pendingTc = lastAssistantWithTools.toolCalls.find(tc => tc.status === 'pending_approval');
      if (pendingTc) {
        dialogStore.showToast('Setujui atau tolak perintah terminal yang sedang menunggu izin terlebih dahulu.', 'warning', 3000);
        return;
      }
    }

    if (provider.type !== 'antigravity' && shouldAutoCompact(chatList, thread.compaction, autoCompactTokens.value, aiLanguage.value)) {
      await compactThread(sid, undefined, { auto: true });
      if (myEpoch !== loopEpoch) return;
    }

    isThinking.value = true;
    activeAbortController = new AbortController();
    let errorReported = false;

    // Create assistant placeholder message - pastikan createdAt selalu lebih baru dari pesan sebelumnya
    const lastMsgTime = chatList.length > 0 ? (chatList[chatList.length - 1]?.createdAt || 0) : 0;
    const assistantMsg = reactive<AiChatMessage>({
      id: `msg_ai_${Date.now()}_${Math.random().toString(36).slice(2, 6)}`,
      role: 'assistant',
      content: '',
      toolCalls: [],
      createdAt: Math.max(Date.now(), lastMsgTime + 1),
    });
    let activeAssistantMsg: AiChatMessage = assistantMsg;
    let startNewBubbleOnNextToken = false;
    chatList.push(assistantMsg);
    thread.updatedAt = Date.now();
    saveState();

    const lastUserMessage = [...chatList].reverse().find((m) => m.role === 'user');
    const hostKey = getHostKeyForSession(sid);
    const hostMem = hostKey ? copilotMemory.value.hosts[hostKey] : undefined;
    const memPrompt = formatMemoryForPrompt(hostMem, lastUserMessage?.content || '', aiLanguage.value);
    lastMemoryPromptStats.value = { ...memPrompt, hostKey };

    const baseSystemPrompt = buildSystemPrompt(sid);
    const systemPrompt = memPrompt.text
      ? `${baseSystemPrompt}\n\n${memPrompt.text}`
      : baseSystemPrompt;

    const contextMessages = buildContextMessagesForLlm(
      chatList.slice(0, -1),
      thread.compaction,
      aiLanguage.value
    );

    try {
      await streamChat(
        provider,
        contextMessages, // compacted context + recent tail, excluding current empty assistant message
        systemPrompt,
        {
          onToken: (token: string) => {
            if (myEpoch !== loopEpoch) return;
            // After an MCP tool call runs inside the same ACP turn, place follow-up
            // analysis in a fresh bubble BELOW the tool cards so it is never hidden above them.
            if (startNewBubbleOnNextToken) {
              const trimmedLeading = token.replace(/^\s+/, '');
              if (!trimmedLeading) return;
              const prevTs = chatList.length > 0 ? (chatList[chatList.length - 1]?.createdAt || 0) : 0;
              const nextMsg = reactive<AiChatMessage>({
                id: `msg_ai_${Date.now()}_${Math.random().toString(36).slice(2, 6)}`,
                role: 'assistant',
                content: trimmedLeading,
                toolCalls: [],
                createdAt: Math.max(Date.now(), prevTs + 1),
              });
              chatList.push(nextMsg);
              activeAssistantMsg = nextMsg;
              startNewBubbleOnNextToken = false;
              thread.updatedAt = Date.now();
              return;
            }
            activeAssistantMsg.content += token;
            thread.updatedAt = Date.now();
          },
          onToolCalls: (tcs: AiToolCall[]) => {
            if (myEpoch !== loopEpoch) return;
            // Ambil hanya 1 perintah pertama untuk sequential discipline
            activeAssistantMsg.toolCalls = tcs.slice(0, 1);
            if (activeAssistantMsg.toolCalls.length > 0) {
              activeAssistantMsg.content = stripToolCallsFromText(activeAssistantMsg.content);
            }
            thread.updatedAt = Date.now();
            saveState();
          },
          onError: (err: any) => {
            if (!errorReported) {
              errorReported = true;
              activeAssistantMsg.content += `\n\n⚠️ Error: ${err?.message || String(err)}`;
            }
            isThinking.value = false;
            activeAbortController = null;
            thread.updatedAt = Date.now();
            saveState();
          },
          onFinish: async () => {
            const wasAborted = myEpoch !== loopEpoch || !activeAbortController || activeAbortController.signal.aborted;
            isThinking.value = false;
            activeAbortController = null;

            if (activeAssistantMsg.toolCalls && activeAssistantMsg.toolCalls.length > 0) {
              activeAssistantMsg.content = stripToolCallsFromText(activeAssistantMsg.content);
            }

            // A finished turn is the natural commit point.
            void flushChatArchive();

            // Jika dibatalkan oleh pengguna (klik Stop), jangan jalankan tool call otomatis
            if (wasAborted) {
              return;
            }

            // Cek apakah ada tool calls lanjutan yang dihasilkan
            if (activeAssistantMsg.toolCalls && activeAssistantMsg.toolCalls.length > 0) {
              if (executionMode.value === 'auto') {
                // Eksekusi otomatis jika BUKAN perintah berbahaya
                const pendingCall = activeAssistantMsg.toolCalls.find(tc => tc.status === 'pending_approval');
                if (pendingCall) {
                  const cmd = (pendingCall.args?.command || pendingCall.args?.cmd || pendingCall.args?.bash || '').trim();
                  if (pendingCall.name === 'exec_command' && isDangerousCommand(cmd)) {
                    captureTurnMemory(sid, thread);
                    dialogStore.showToast('Perintah berisiko tinggi memerlukan persetujuan manual', 'warning', 3000);
                  } else if (pendingCall.name === 'db_execute_query' && (isDbMutation(pendingCall.args?.query || '') || pendingCall.args?.include_data_for_ai)) {
                    captureTurnMemory(sid, thread);
                    dialogStore.showToast(
                      isDbMutation(pendingCall.args?.query || '')
                        ? 'Query modifikasi/penghapusan database memerlukan persetujuan manual'
                        : 'Pengiriman baris data database ke AI memerlukan persetujuan manual',
                      'warning',
                      3500
                    );
                  } else if (copilotMode.value === 'plan' && (pendingCall.name === 'write_file' || (pendingCall.name === 'db_execute_query' && isDbMutation(pendingCall.args?.query || '')))) {
                    captureTurnMemory(sid, thread);
                    dialogStore.showToast('Modifikasi dicegah dalam Mode Plan (Read-Only)', 'warning', 3000);
                  } else {
                    let executed = false;
                    isThinking.value = true;
                    try {
                      const result = await executeTool(sid, pendingCall);
                      if (myEpoch !== loopEpoch) {
                        isThinking.value = false;
                        return;
                      }
                      const toolContent = typeof result === 'string' ? result : JSON.stringify(result, null, 2);
                      chatList.push({
                        id: `msg_tool_${Date.now()}`,
                        role: 'tool',
                        toolCallId: pendingCall.id,
                        content: toolContent,
                        createdAt: Date.now(),
                      });
                      executed = true;
                    } catch (e: any) {
                      if (myEpoch !== loopEpoch) {
                        isThinking.value = false;
                        return;
                      }
                      chatList.push({
                        id: `msg_tool_err_${Date.now()}`,
                        role: 'tool',
                        toolCallId: pendingCall.id,
                        content: aiLanguage.value === 'id'
                          ? `Gagal mengeksekusi ${pendingCall.name}: ${e.message || String(e)}`
                          : `Error executing ${pendingCall.name}: ${e.message || String(e)}`,
                        createdAt: Date.now(),
                      });
                      executed = true;
                    }
                    if (executed && myEpoch === loopEpoch) {
                      thread.updatedAt = Date.now();
                      saveState();
                      await continueAgentLoop(sid, stepCount + 1);
                    } else {
                      isThinking.value = false;
                    }
                  }
                }
              }
            } else {
              // Jika TIDAK ADA tool calls lanjutan yang dipanggil AI pada giliran ini
              const prevMsg = chatList[chatList.length - 2];
              if (prevMsg && prevMsg.role === 'tool') {
                if (!activeAssistantMsg.content || activeAssistantMsg.content.trim().length === 0) {
                  const contentStr = typeof prevMsg.content === 'string' ? prevMsg.content : JSON.stringify(prevMsg.content || '');
                  const hasError = /\b(error|failed|fatal|denied|cannot|not found|refused|rejected)\b/i.test(contentStr);

                  if (hasError) {
                    activeAssistantMsg.content = aiLanguage.value === 'id'
                      ? `⚠️ Perintah terminal sebelumnya menghasilkan kendala atau error:\n\`\`\`\n${contentStr.slice(0, 400)}\n\`\`\`\nAI belum melanjutkan eksekusi. Silakan klik tombol **✨ Lanjutkan Analisis Masalah** di bawah atau berikan instruksi tambahan.`
                      : `⚠️ The previous terminal command encountered an issue or error:\n\`\`\`\n${contentStr.slice(0, 400)}\n\`\`\`\nPlease click **✨ Continue Analysis** or provide further instructions.`;
                  } else {
                    activeAssistantMsg.content = aiLanguage.value === 'id'
                      ? '✅ Perintah di server telah selesai dieksekusi.'
                      : '✅ Server command execution finished.';
                  }
                }
                dialogStore.showToast(aiLanguage.value === 'id' ? 'Respon AI Copilot selesai' : 'AI Copilot response completed', 'info', 2000);
              }
              // Commit memory once when the full multi-step turn completes
              captureTurnMemory(sid, thread);
            }

            thread.updatedAt = Date.now();
            saveState();
          },
        },
        activeAbortController.signal,
        copilotMode.value,
        aiLanguage.value,
        {
          threadId: thread.id,
          sessionId: sid,
          onMcpToolCall: provider.type === 'antigravity'
            ? async (req) => {
                if (myEpoch !== loopEpoch) {
                  return { ok: false, content: 'Permintaan dihentikan oleh pengguna.' };
                }
                const tc = reactive<AiToolCall>({
                  id: req.requestId,
                  name: req.toolName,
                  args: req.arguments || {},
                  status: 'pending_approval',
                });
                if (!activeAssistantMsg.toolCalls) {
                  activeAssistantMsg.toolCalls = [];
                }
                activeAssistantMsg.toolCalls.push(tc);
                startNewBubbleOnNextToken = true;
                thread.updatedAt = Date.now();
                saveState();

                const cmd = String(tc.args?.command || tc.args?.cmd || tc.args?.bash || '').trim();
                const blockedInPlan = copilotMode.value === 'plan' && (
                  tc.name === 'write_file'
                  || tc.name === 'setup_security_hardening'
                  || (tc.name === 'db_execute_query' && isDbMutation(tc.args?.query || ''))
                  || (tc.name === 'exec_command' && isDangerousCommand(cmd))
                );
                if (blockedInPlan) {
                  tc.status = 'rejected';
                  tc.error = 'Modifikasi dicegah dalam Mode Plan (Read-Only).';
                  thread.updatedAt = Date.now();
                  saveState();
                  return {
                    ok: false,
                    content: 'Aksi ditolak: Mode saat ini adalah PLAN (Read-Only). Gunakan perintah read-only atau minta pengguna mengubah ke Mode BUILD.',
                  };
                }

                const needsApproval = executionMode.value !== 'auto'
                  || (tc.name === 'exec_command' && isDangerousCommand(cmd))
                  || (tc.name === 'db_execute_query' && (isDbMutation(tc.args?.query || '') || Boolean(tc.args?.include_data_for_ai)));

                if (needsApproval) {
                  if (executionMode.value === 'auto') {
                    dialogStore.showToast(
                      tc.name === 'db_execute_query'
                        ? (isDbMutation(tc.args?.query || '')
                          ? 'Query modifikasi/penghapusan database memerlukan persetujuan manual'
                          : 'Pengiriman baris data database ke AI memerlukan persetujuan manual')
                        : 'Perintah berisiko tinggi memerlukan persetujuan manual',
                      'warning',
                      3500
                    );
                  }
                  const approved = await new Promise<boolean>((resolve) => {
                    pendingMcpResolvers.set(tc.id, resolve);
                  });
                  pendingMcpResolvers.delete(tc.id);
                  if (!approved || myEpoch !== loopEpoch) {
                    tc.status = 'rejected';
                    thread.updatedAt = Date.now();
                    saveState();
                    return {
                      ok: false,
                      content: 'User menolak eksekusi aksi ini. Jangan ulangi perintah yang sama, berikan kesimpulan atau alternatif.',
                    };
                  }
                }

                try {
                  const result = await executeTool(sid, tc);
                  const content = typeof result === 'string' ? result : JSON.stringify(result, null, 2);
                  thread.updatedAt = Date.now();
                  saveState();
                  return { ok: true, content };
                } catch (e: any) {
                  const errMsg = e?.message || String(e);
                  tc.status = 'failed';
                  tc.error = errMsg;
                  thread.updatedAt = Date.now();
                  saveState();
                  return { ok: false, content: errMsg };
                }
              }
            : undefined,
        }
      );
    } catch (err: any) {
      if (err?.name !== 'AbortError' && !errorReported) {
        errorReported = true;
        const prefix = aiLanguage.value === 'id' ? '⚠️ Kendala Koneksi' : '⚠️ Connection Error';
        activeAssistantMsg.content += `\n\n${prefix}: ${err?.message || String(err)}`;
      }
      isThinking.value = false;
      activeAbortController = null;
      thread.updatedAt = Date.now();
      saveState();
    }
  }

  function getHostKeyForSession(sessionId?: string): string | null {
    const targetSid = sessionId || selectedSessionId.value || 'default';
    // 1. Database targets (`db_<id>` or raw database connection ID)
    const dbRawId = targetSid.startsWith('db_') ? targetSid.slice(3) : targetSid;
    const dbConn = (vaultStore.vault.databases || []).find((d) => d.id === dbRawId || d.id === targetSid);
    if (dbConn?.host) return normalizeHostKey(dbConn.host);

    // 2. SSH session configs from vault
    const sshSession = vaultStore.vault.sessions.find((s) => s.id === targetSid);
    if (sshSession?.host) return normalizeHostKey(sshSession.host);

    // 3. Matching open tab (never fall back to an unrelated active tab when targetSid is explicit)
    const matchedTab = sessionStore.tabs.find(
      (t) =>
        t.id === targetSid ||
        t.sessionConfig?.id === targetSid ||
        (t.dbConnection && (t.dbConnection.id === dbRawId || t.dbConnection.id === targetSid)),
    );
    if (matchedTab?.sessionConfig?.host) return normalizeHostKey(matchedTab.sessionConfig.host);
    if (matchedTab?.dbConnection?.host) return normalizeHostKey(matchedTab.dbConnection.host);

    if (targetSid === 'default' && activeTab.value) {
      if (activeTab.value.sessionConfig?.host) return normalizeHostKey(activeTab.value.sessionConfig.host);
      if (activeTab.value.dbConnection?.host) return normalizeHostKey(activeTab.value.dbConnection.host);
    }
    return null;
  }

  function getOrCreateHostMemory(hostKey: string): HostCopilotMemory {
    let entry = copilotMemory.value.hosts[hostKey];
    if (!entry) {
      entry = createEmptyHostMemory(hostKey);
      copilotMemory.value.hosts[hostKey] = entry;
    }
    return entry;
  }

  function captureTurnMemory(targetSid: string, targetThread: AiChatThread) {
    const hostKey = getHostKeyForSession(targetSid);
    if (!hostKey) return;
    const msgs = targetThread.messages;
    let lastUserIdx = -1;
    for (let i = msgs.length - 1; i >= 0; i--) {
      if (msgs[i]?.role === 'user') {
        lastUserIdx = i;
        break;
      }
    }
    if (lastUserIdx === -1) return;
    const userMsg = msgs[lastUserIdx];
    if (!userMsg?.content) return;

    const turnAssistantMsgs = msgs.slice(lastUserIdx + 1).filter((m) => m.role === 'assistant');
    const turnToolCalls: AiToolCall[] = [];
    const assistantTexts: string[] = [];
    for (const m of turnAssistantMsgs) {
      if (m.content) assistantTexts.push(m.content);
      if (m.toolCalls?.length) {
        turnToolCalls.push(...m.toolCalls);
      }
    }

    const existingMem = copilotMemory.value.hosts[hostKey];
    const hostMem = existingMem || createEmptyHostMemory(hostKey);
    const beforeUpdatedAt = hostMem.updatedAt;

    if (turnToolCalls.length > 0) {
      extractFactsFromToolOutputs(hostMem, turnToolCalls);
      recordSuccessfulPlaybook(hostMem, userMsg.content, turnToolCalls, Date.now(), userMsg.id);
    }
    if (isSecurityQuery(userMsg.content) && hostMem.incidents.length > 0) {
      markIncidentsChecked(hostMem);
    }
    extractSecurityIncidentFromTurn(hostMem, userMsg.content, assistantTexts.join('\n'), turnToolCalls);

    const hasData = hostMem.facts.length > 0 || hostMem.playbooks.length > 0 || hostMem.incidents.length > 0;
    if (hasData && (!existingMem || hostMem.updatedAt !== beforeUpdatedAt)) {
      copilotMemory.value.hosts[hostKey] = hostMem;
      scheduleCopilotMemorySave(copilotMemory.value);
    }
  }

  function deleteHostMemoryEntry(kind: 'fact' | 'playbook' | 'incident', itemId: string, sessionId?: string): boolean {
    const hostKey = getHostKeyForSession(sessionId);
    if (!hostKey) return false;
    const hostMem = copilotMemory.value.hosts[hostKey];
    if (!hostMem) return false;
    const deleted = deleteHostMemoryItem(hostMem, kind, itemId);
    if (deleted) {
      scheduleCopilotMemorySave(copilotMemory.value);
      void flushCopilotMemory();
    }
    return deleted;
  }

  function getHostMemorySummary(sessionId?: string) {
    const hostKey = getHostKeyForSession(sessionId);
    const mem = hostKey ? copilotMemory.value.hosts[hostKey] : undefined;
    return {
      hostKey,
      factsCount: mem?.facts.length || 0,
      playbooksCount: mem?.playbooks.length || 0,
      incidentsCount: mem?.incidents.length || 0,
      facts: mem?.facts || [],
      playbooks: mem?.playbooks || [],
      incidents: mem?.incidents || [],
    };
  }

  function clearHostMemory(sessionId?: string): boolean {
    const hostKey = getHostKeyForSession(sessionId);
    if (!hostKey || !copilotMemory.value.hosts[hostKey]) return false;
    delete copilotMemory.value.hosts[hostKey];
    scheduleCopilotMemorySave(copilotMemory.value);
    void flushCopilotMemory();
    return true;
  }

  function rememberHostNote(noteText: string, sessionId?: string): { ok: boolean; kind: 'incident' | 'fact' | null; hostKey: string | null } {
    const hostKey = getHostKeyForSession(sessionId);
    const trimmed = noteText.trim();
    if (!hostKey || !trimmed) return { ok: false, kind: null, hostKey };
    const entry = getOrCreateHostMemory(hostKey);
    if (isSecurityQuery(trimmed)) {
      recordSecurityIncident(entry, {
        title: trimmed.slice(0, 120),
        vector: 'User Reported Security History',
        indicators: trimmed.match(/(?:\/[A-Za-z0-9._-]+)+/g) || [],
        status: 'monitoring',
      });
      scheduleCopilotMemorySave(copilotMemory.value);
      return { ok: true, kind: 'incident', hostKey };
    }
    upsertServerFact(entry, {
      category: 'habit',
      key: `Catatan ${entry.facts.length + 1}`,
      value: trimmed,
    });
    scheduleCopilotMemorySave(copilotMemory.value);
    return { ok: true, kind: 'fact', hostKey };
  }

  return {
    providers,
    activeProviderId,
    activeProvider,
    isDrawerOpen,
    isProviderModalOpen,
    openProviderModal,
    closeProviderModal,
    executionMode,
    copilotMode,
    aiLanguage,
    maxAutoSteps,
    pausedAtStepLimitThreadId,
    autoCompactTokens,
    isCompacting,
    commandTimeoutSeconds,
    lastMemoryPromptStats,
    selectedSessionId,
    threads,
    activeThreadId,
    activeThread,
    currentSessionThreads,
    messages,
    isThinking,
    isExecutingTool,
    toggleDrawer,
    openDrawer,
    closeDrawer,
    saveProvider,
    deleteProvider,
    getProviderWithSecret,
    setActiveProvider,
    setActiveModel,
    setExecutionMode,
    setCopilotMode,
    setAiLanguage,
    setMaxAutoSteps,
    setAutoCompactTokens,
    setCommandTimeoutSeconds,
    saveState,
    getActiveContextTokens,
    clearThreadCompaction,
    compactThread,
    createNewThread,
    switchThread,
    deleteThread,
    clearThreadMessages,
    getSessionMessages,
    clearMessages,
    sendMessage,
    continueAgentLoop,
    sendPromptWithContext,
    runEphemeralAnalysis,
    ensureSessionConnected,
    approveToolCall,
    rejectToolCall,
    cancelRunningTool,
    retryToolCall,
    stopThinking,
    flushState,
    getHostKeyForSession,
    getHostMemorySummary,
    clearHostMemory,
    deleteHostMemoryEntry,
    rememberHostNote,
  };
});
