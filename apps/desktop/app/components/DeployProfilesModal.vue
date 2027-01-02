<template>
  <div
    v-if="isOpen"
    class="fixed inset-0 z-50 flex items-center justify-center bg-black/75 backdrop-blur-sm p-2 sm:p-4"
    @click.self="handleClose"
    @click.stop
  >
    <div
      class="bg-[#12151e] border border-[#262c3d] rounded-xl shadow-2xl w-full max-w-6xl h-[92vh] flex flex-col overflow-hidden text-slate-200 select-none"
      @click.stop
    >
      <header class="bg-[#141824] border-b border-[#262c3d] px-4 py-3 flex flex-wrap items-center justify-between gap-3 shrink-0">
        <div class="flex items-center gap-3 min-w-0">
          <div class="w-9 h-9 rounded-lg bg-indigo-950/60 border border-indigo-600/40 text-indigo-300 flex items-center justify-center shrink-0">
            <Icon icon="lucide:rocket" class="w-5 h-5" />
          </div>
          <div class="min-w-0">
            <h2 class="text-sm font-bold text-slate-100">Deploy Profiles (1-Klik Pull, Build &amp; Rollback)</h2>
            <p class="text-[11px] text-slate-400 font-mono truncate mt-0.5">{{ hostTitle }}</p>
          </div>
        </div>
        <div class="flex items-center gap-2">
          <button
            @click="isGuideOpen = !isGuideOpen"
            :class="['h-8 px-2.5 border rounded-lg text-xs inline-flex items-center gap-1.5 cursor-pointer', isGuideOpen ? 'bg-indigo-600/20 border-indigo-500/60 text-indigo-200' : 'bg-[#1e2333] border-[#2e374d] text-slate-300']"
          >
            <Icon icon="lucide:book-open" class="w-3.5 h-3.5" />
            <span>Panduan</span>
          </button>
          <button @click="handleClose" class="h-8 w-8 flex items-center justify-center text-slate-400 hover:text-rose-400 hover:bg-rose-500/15 rounded-lg cursor-pointer">
            <Icon icon="lucide:x" class="w-4 h-4" />
          </button>
        </div>
      </header>

      <DeployGuidePanel v-if="isGuideOpen" />

      <div class="flex-1 flex flex-col md:flex-row min-h-0 overflow-hidden">
        <!-- Left Sidebar: Profile list -->
        <aside class="w-full md:w-64 border-b md:border-b-0 md:border-r border-[#262c3d] bg-[#0e1119] flex flex-col shrink-0">
          <div class="p-3 border-b border-[#1f2638] space-y-2">
            <button @click="openNewProfile" class="w-full py-1.5 rounded-lg bg-indigo-600 hover:bg-indigo-500 text-white text-xs font-semibold cursor-pointer">+ Profil Baru</button>
            <button @click="detectFromApps" :disabled="isDetecting" class="w-full py-1.5 rounded-lg bg-[#182135] hover:bg-[#22304c] border border-[#2a344c] text-cyan-300 text-xs cursor-pointer">
              {{ isDetecting ? 'Mendeteksi...' : 'Deteksi dari Aplikasi' }}
            </button>
          </div>
          <div class="flex-1 overflow-y-auto p-2 space-y-1">
            <button
              v-for="p in sessionProfiles"
              :key="p.id"
              @click="selectProfile(p.id)"
              :class="[
                'w-full text-left p-2.5 rounded-lg border transition cursor-pointer',
                selectedProfileId === p.id ? 'bg-indigo-950/40 border-indigo-600/60 text-white' : 'bg-transparent border-transparent text-slate-300 hover:bg-[#171d2c]'
              ]"
            >
              <div class="text-xs font-semibold truncate">{{ p.name }}</div>
              <div class="text-[10px] font-mono text-slate-400 truncate">{{ p.preset }} · {{ p.branch }}</div>
              <div class="text-[10px] font-mono text-slate-500 truncate">{{ p.app_path }}</div>
            </button>
            <div v-if="sessionProfiles.length === 0" class="text-center text-[11px] text-slate-500 py-8 px-2">
              Belum ada profil deploy untuk server ini.
            </div>
          </div>
        </aside>

        <!-- Main Workspace -->
        <section class="flex-1 flex flex-col min-h-0 overflow-hidden bg-[#0b0e15]">
          <div v-if="!activeProfile" class="h-full flex items-center justify-center p-6">
            <div class="max-w-lg border border-dashed border-[#26324b] bg-[#0f1420] rounded-xl p-6 space-y-3 text-xs">
              <div class="font-bold text-slate-100">Belum Ada Profil Deploy Dipilih</div>
              <p class="text-[11px] text-slate-400 leading-relaxed">
                Profil Deploy menyimpan langkah <code class="font-mono text-slate-200">git pull</code>, build, migrasi, reload service, dan health check terenkripsi di Vault (ikut Cloud Sync).
              </p>
              <ol class="list-decimal pl-5 space-y-1 text-[11px] text-slate-300 leading-relaxed">
                <li>Klik <strong>+ Profil Baru</strong> atau <strong>Deteksi dari Aplikasi</strong> di panel kiri.</li>
                <li>Pilih preset stack (Node/PM2, Bun, Laravel, Docker Compose, dll.) dan branch Git.</li>
                <li>Klik <strong>Pre-flight</strong> sebelum <strong>Deploy Sekarang</strong>, dan gunakan tab <strong>Riwayat &amp; Rollback</strong> bila perlu kembali ke commit sebelumnya.</li>
              </ol>
            </div>
          </div>

          <template v-else>
            <!-- Profile Header -->
            <div class="p-4 border-b border-[#1f2638] bg-[#10141f] flex flex-wrap items-center justify-between gap-2 shrink-0">
              <div class="min-w-0">
                <div class="flex items-center gap-2 flex-wrap">
                  <h3 class="text-sm font-bold text-slate-100">{{ activeProfile.name }}</h3>
                  <span class="px-2 py-0.5 rounded text-[10px] font-mono bg-indigo-950/70 text-indigo-300 border border-indigo-700/50">{{ activeProfile.preset }}</span>
                  <span class="px-2 py-0.5 rounded text-[10px] font-mono bg-[#192032] text-slate-300">{{ activeProfile.branch }}</span>
                </div>
                <div class="text-[11px] font-mono text-slate-400 truncate mt-0.5">{{ activeProfile.app_path }}</div>
              </div>
              <div class="flex flex-wrap items-center gap-2">
                <button @click="runPreflight" :disabled="isPreflighting || isRunning" class="px-2.5 py-1.5 rounded-lg bg-[#182135] hover:bg-[#22304c] border border-[#2a344c] text-xs text-slate-200 cursor-pointer">
                  {{ isPreflighting ? 'Mengecek...' : 'Pre-flight' }}
                </button>
                <button @click="openEditProfile(activeProfile)" :disabled="isRunning" class="px-2.5 py-1.5 rounded-lg bg-[#182135] hover:bg-[#22304c] border border-[#2a344c] text-xs text-slate-200 cursor-pointer">Edit</button>
                <button @click="deleteProfile(activeProfile)" :disabled="isRunning" class="px-2.5 py-1.5 rounded-lg bg-rose-950/50 hover:bg-rose-900/70 text-rose-300 text-xs cursor-pointer">Hapus</button>
                <button v-if="isRunning" @click="confirmStopActiveStream" class="px-3 py-1.5 rounded-lg bg-rose-700 hover:bg-rose-600 text-white text-xs font-semibold cursor-pointer">Hentikan</button>
                <button v-else @click="startDeploy" :disabled="isPreflighting" class="px-3.5 py-1.5 rounded-lg bg-emerald-600 hover:bg-emerald-500 text-white text-xs font-semibold cursor-pointer">Deploy Sekarang</button>
              </div>
            </div>

            <!-- Inner Tabs -->
            <div class="px-4 border-b border-[#1f2638] bg-[#0e121c] flex gap-1 pt-1 shrink-0 text-xs">
              <button @click="innerTab = 'pipeline'" :class="['px-3 py-1.5 rounded-t border border-b-0 cursor-pointer', innerTab === 'pipeline' ? 'bg-[#0b0e15] text-indigo-200 border-[#1f2638]' : 'text-slate-400 border-transparent']">Pipeline &amp; Output Live</button>
              <button @click="innerTab = 'history'" :class="['px-3 py-1.5 rounded-t border border-b-0 cursor-pointer', innerTab === 'history' ? 'bg-[#0b0e15] text-indigo-200 border-[#1f2638]' : 'text-slate-400 border-transparent']">Riwayat &amp; Rollback ({{ profileHistory.length }})</button>
            </div>

            <!-- Pipeline View -->
            <div v-show="innerTab === 'pipeline'" class="flex-1 overflow-y-auto p-4 space-y-3">
              <!-- Preflight Card -->
              <div v-if="preflight" class="border rounded-lg p-3 text-xs space-y-1.5" :class="preflight.warnings.length ? 'bg-amber-950/25 border-amber-700/50' : 'bg-emerald-950/20 border-emerald-800/40'">
                <div class="flex flex-wrap items-center justify-between gap-2">
                  <span class="font-semibold" :class="preflight.warnings.length ? 'text-amber-300' : 'text-emerald-300'">
                    Pre-flight: {{ preflight.isDirty ? 'Working tree kotor' : (preflight.exists ? 'Siap' : 'Folder hilang') }}
                  </span>
                  <span class="font-mono text-[11px] text-slate-300">
                    {{ preflight.currentBranch || '-' }} @ {{ preflight.currentCommitShort || '-' }} · Disk {{ preflight.diskAvailHuman }} bebas ({{ preflight.diskUsedPercent }}%)
                  </span>
                </div>
                <div v-if="preflight.currentCommitSubject" class="text-[11px] text-slate-400 truncate">{{ preflight.currentCommitSubject }}</div>
                <ul v-if="preflight.warnings.length" class="list-disc pl-4 text-[11px] text-amber-200 space-y-0.5">
                  <li v-for="(w, i) in preflight.warnings" :key="i">{{ w }}</li>
                </ul>
                <pre v-if="preflight.dirtyFiles.length" class="bg-[#090c13] rounded p-2 text-[10px] font-mono text-amber-200/90 max-h-24 overflow-y-auto">{{ preflight.dirtyFiles.join('\n') }}</pre>
              </div>

              <!-- Step Trackers -->
              <div class="space-y-1.5">
                <div
                  v-for="(st, idx) in enabledSteps"
                  :key="st.id"
                  class="flex items-center justify-between gap-2 px-3 py-2 rounded-lg border bg-[#101521]"
                  :class="stepBorderClass(st.id)"
                >
                  <div class="flex items-center gap-2 min-w-0">
                    <span class="w-5 h-5 rounded-full flex items-center justify-center text-[10px] font-mono shrink-0" :class="stepDotClass(st.id)">{{ idx + 1 }}</span>
                    <div class="min-w-0">
                      <div class="text-xs font-medium text-slate-100">{{ st.label }}</div>
                      <div class="text-[10px] font-mono text-slate-400 truncate">{{ st.command }}</div>
                    </div>
                  </div>
                  <span class="text-[10px] font-mono shrink-0">{{ stepStatusText(st.id) }}</span>
                </div>
              </div>

              <!-- Live Console -->
              <div class="border border-[#1f2638] rounded-xl overflow-hidden bg-[#07090f]">
                <div class="px-3 py-1.5 border-b border-[#1c2333] bg-[#0f131d] flex items-center justify-between text-[11px]">
                  <span class="font-mono text-slate-400">Output Live Stream</span>
                  <div class="flex items-center gap-2">
                    <button @click="copyLog" class="px-2 py-0.5 rounded bg-[#182032] text-slate-300 cursor-pointer">Salin</button>
                    <button @click="analyzeLogWithAi" :disabled="!renderedLog" class="px-2 py-0.5 rounded bg-purple-950/60 border border-purple-700/50 text-purple-200 disabled:opacity-40 cursor-pointer">Analisa AI</button>
                  </div>
                </div>
                <pre ref="logPreRef" class="p-3 text-[11px] font-mono text-slate-200 whitespace-pre-wrap break-all h-64 overflow-y-auto select-text">{{ renderedLog || 'Klik Pre-flight atau Deploy Sekarang untuk memulai.' }}</pre>
              </div>
            </div>

            <!-- History & Rollback View -->
            <div v-show="innerTab === 'history'" class="flex-1 overflow-y-auto p-4 space-y-2">
              <div v-if="profileHistory.length === 0" class="text-center text-slate-500 text-xs py-12">Belum ada riwayat deploy.</div>
              <div v-for="h in profileHistory" :key="h.id" class="bg-[#101521] border border-[#212a40] rounded-lg p-3 space-y-1.5">
                <div class="flex flex-wrap items-center justify-between gap-2">
                  <div class="flex items-center gap-2">
                    <span class="px-1.5 py-0.5 rounded text-[10px] font-mono uppercase" :class="h.status === 'success' ? 'bg-emerald-950/70 text-emerald-300' : 'bg-rose-950/70 text-rose-300'">{{ h.status }}</span>
                    <span class="text-xs font-semibold text-slate-100">{{ h.action === 'rollback' ? 'Rollback' : 'Deploy' }}</span>
                    <span class="text-[11px] font-mono text-slate-400">{{ h.prevCommit.slice(0, 7) || '?' }} → {{ h.newCommit.slice(0, 7) || '?' }}</span>
                  </div>
                  <div class="flex items-center gap-2">
                    <span class="text-[10px] font-mono text-slate-500">{{ h.startedAt.slice(0, 19).replace('T', ' ') }} · {{ h.durationSec }}s</span>
                    <button
                      v-if="h.prevCommit && /^[0-9a-f]{7,40}$/i.test(h.prevCommit)"
                      @click="promptRollback(h.prevCommit)"
                      :disabled="isRunning"
                      class="px-2 py-0.5 rounded bg-amber-950/60 hover:bg-amber-900/70 border border-amber-700/50 text-amber-200 text-[10px] cursor-pointer"
                    >Rollback ke {{ h.prevCommit.slice(0, 7) }}</button>
                  </div>
                </div>
                <div v-if="h.failedStep" class="text-[11px] text-rose-300">Step gagal: {{ h.failedStep }}</div>
              </div>
            </div>
          </template>
        </section>
      </div>
    </div>

    <DeployProfileFormModal
      ref="formModalRef"
      :is-open="isFormOpen"
      :session-id="vaultSessionId || sessionId"
      :initial-profile="editingProfile"
      @close="isFormOpen = false"
      @save="handleSaveProfile"
    />

    <!-- Rollback Confirm Modal -->
    <Teleport to="body">
      <div v-if="rollbackTargetSha" class="fixed inset-0 z-[70] flex items-center justify-center bg-black/75 backdrop-blur-sm p-4" @click.self="rollbackTargetSha = ''">
        <div class="bg-[#141824] border border-amber-700/60 rounded-xl max-w-md w-full p-5 space-y-3 text-slate-200 shadow-2xl">
          <h3 class="text-sm font-bold text-amber-300">Konfirmasi Rollback Git</h3>
          <p class="text-xs text-slate-300">
            Repositori akan di-reset ke commit <code class="font-mono text-white">{{ rollbackTargetSha }}</code> lalu step build/reload dijalankan ulang (migrasi DB dilewati).
          </p>
          <label class="flex items-start gap-2 text-xs text-amber-200 cursor-pointer">
            <input type="checkbox" v-model="rollbackAckDb" class="mt-0.5 rounded bg-[#0b0e15] border-amber-600" />
            <span>Saya paham rollback Git tidak otomatis membatalkan perubahan skema database.</span>
          </label>
          <div class="flex justify-end gap-2 pt-2">
            <button @click="rollbackTargetSha = ''" class="px-3 py-1.5 rounded bg-[#1e2436] text-xs cursor-pointer">Batal</button>
            <button @click="executeRollback" :disabled="!rollbackAckDb" class="px-3 py-1.5 rounded bg-amber-600 hover:bg-amber-500 disabled:opacity-40 text-white text-xs font-semibold cursor-pointer">Jalankan Rollback</button>
          </div>
        </div>
      </div>
    </Teleport>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, watch, nextTick, onMounted, onUnmounted } from 'vue';
import { Icon } from '@iconify/vue';
import { useVaultStore } from '../stores/vaultStore.js';
import { useDialogStore } from '../stores/dialogStore.js';
import { useAiAgentStore } from '../stores/aiAgentStore.js';
import { tauriBridge } from '../services/tauriBridge.js';
import { parseRunningApps } from '../utils/appsParser.js';
import { sanitizeLogsForAi } from '../utils/logSanitizer.js';
import { createSafeNonce } from '../utils/shellSafe.js';
import DeployGuidePanel from './DeployGuidePanel.vue';
import DeployProfileFormModal from './DeployProfileFormModal.vue';
import {
  suggestProfilesFromApps,
  buildPreflightCommand,
  parsePreflightOutput,
  buildDeployScript,
  buildRollbackScript,
  buildStreamedDeployWrapper,
  createDeployMarkerParser,
  type DeployProfile,
  type DeployPreflightResult,
  type DeployHistoryItem,
  type StepMarkerEvent,
} from '../utils/deployProfiles.js';

const props = defineProps<{
  isOpen: boolean;
  sessionId: string;
  vaultSessionId?: string;
  hostTitle: string;
}>();

const emit = defineEmits(['close']);
const vaultStore = useVaultStore();
const dialogStore = useDialogStore();
const aiStore = useAiAgentStore();

const isGuideOpen = ref(false);
const isDetecting = ref(false);
const isPreflighting = ref(false);
const isRunning = ref(false);
const isFormOpen = ref(false);
const formModalRef = ref<InstanceType<typeof DeployProfileFormModal> | null>(null);
const editingProfile = ref<DeployProfile | null>(null);
const selectedProfileId = ref('');
const innerTab = ref<'pipeline' | 'history'>('pipeline');
const preflight = ref<DeployPreflightResult | null>(null);
const stepStates = ref<Record<string, 'pending' | 'running' | 'ok' | 'fail'>>({});
const historyList = ref<DeployHistoryItem[]>([]);
const rollbackTargetSha = ref('');
const rollbackAckDb = ref(false);

const renderedLog = ref('');
const logPreRef = ref<HTMLPreElement | null>(null);
let rawLogBuffer = '';
let logFlushTimer: ReturnType<typeof setTimeout> | null = null;
const MAX_LOG_CHARS = 80_000;

let activeStreamId = '';
let unlistenChunk: (() => void) | null = null;
let unlistenEnd: (() => void) | null = null;
let streamSeq = 0;

const ownerId = computed(() => props.vaultSessionId || props.sessionId);
const sessionProfiles = computed(() =>
  ((vaultStore.vault.deploy_profiles || []) as DeployProfile[]).filter((p) => p.session_id === ownerId.value),
);
const activeProfile = computed(() =>
  sessionProfiles.value.find((p) => p.id === selectedProfileId.value) || null,
);
const enabledSteps = computed(() =>
  activeProfile.value ? activeProfile.value.steps.filter((s) => s.enabled && s.command.trim()) : [],
);
const profileHistory = computed(() =>
  activeProfile.value ? historyList.value.filter((h) => h.profileId === activeProfile.value!.id) : [],
);

const historyKey = computed(() => `deploy_history_${ownerId.value.replace(/[^a-zA-Z0-9_-]/g, '_')}.json`);

async function loadHistory() {
  try {
    const raw = await tauriBridge.localStateLoad(historyKey.value);
    if (raw) {
      const parsed = JSON.parse(raw);
      if (Array.isArray(parsed)) historyList.value = parsed;
    }
  } catch {
    /* ignore missing file */
  }
}

async function saveHistoryItem(item: DeployHistoryItem) {
  historyList.value = [item, ...historyList.value].slice(0, 60);
  try {
    await tauriBridge.localStateSave(historyKey.value, JSON.stringify(historyList.value));
  } catch (err: any) {
    dialogStore.showToast(`Gagal menyimpan riwayat deploy lokal: ${err}`, 'warning');
  }
}

function selectProfile(id: string) {
  selectedProfileId.value = id;
  preflight.value = null;
  stepStates.value = {};
  rawLogBuffer = '';
  renderedLog.value = '';
}

function openNewProfile() {
  editingProfile.value = null;
  isFormOpen.value = true;
}

function openEditProfile(p: DeployProfile) {
  editingProfile.value = p;
  isFormOpen.value = true;
}

async function handleSaveProfile(p: DeployProfile) {
  await vaultStore.saveDeployProfile(p);
  isFormOpen.value = false;
  selectedProfileId.value = p.id;
  dialogStore.showToast(`Profil "${p.name}" disimpan ke Vault.`, 'success');
}

async function deleteProfile(p: DeployProfile) {
  const ok = await dialogStore.confirm({
    title: `Hapus Profil "${p.name}"?`,
    description: 'Profil akan dihapus dari Vault (tidak menghapus folder aplikasi di server).',
    confirmText: 'Hapus',
    isDestructive: true,
  });
  if (!ok) return;
  await vaultStore.removeDeployProfile(p.id);
  selectedProfileId.value = sessionProfiles.value[0]?.id || '';
}

async function detectFromApps() {
  isDetecting.value = true;
  try {
    const raw = await tauriBridge.sshListRunningApps(props.sessionId);
    const apps = parseRunningApps(raw);
    const suggested = suggestProfilesFromApps(apps, ownerId.value);
    if (suggested.length === 0) {
      dialogStore.showToast('Tidak ditemukan aplikasi baru yang dapat disarankan.', 'info');
      return;
    }
    const existingPaths = new Set(sessionProfiles.value.map((p) => p.app_path));
    const fresh = suggested.filter((s) => !existingPaths.has(s.app_path));
    if (fresh.length === 0) {
      dialogStore.showToast('Semua aplikasi terdeteksi sudah memiliki profil.', 'info');
      return;
    }
    for (const p of fresh) {
      await vaultStore.saveDeployProfile(p);
    }
    selectedProfileId.value = fresh[0]!.id;
    dialogStore.showToast(`${fresh.length} profil deploy ditambahkan dari hasil deteksi.`, 'success');
  } catch (err: any) {
    dialogStore.showToast(`Gagal mendeteksi aplikasi: ${err}`, 'error');
  } finally {
    isDetecting.value = false;
  }
}

async function runPreflight() {
  if (!activeProfile.value) return;
  isPreflighting.value = true;
  try {
    const out = await tauriBridge.sshExecSudoCommand(
      props.sessionId,
      buildPreflightCommand(activeProfile.value, false, true),
      false,
    );
    preflight.value = parsePreflightOutput(out);
  } catch (err: any) {
    dialogStore.showToast(`Pre-flight gagal: ${err}`, 'error');
  } finally {
    isPreflighting.value = false;
  }
}

function appendLog(chunk: string) {
  rawLogBuffer += chunk;
  if (rawLogBuffer.length > MAX_LOG_CHARS) {
    rawLogBuffer = rawLogBuffer.slice(-MAX_LOG_CHARS);
  }
  if (!logFlushTimer) {
    logFlushTimer = setTimeout(() => {
      logFlushTimer = null;
      renderedLog.value = rawLogBuffer;
      nextTick(() => {
        if (logPreRef.value) logPreRef.value.scrollTop = logPreRef.value.scrollHeight;
      });
    }, 80);
  }
}

async function confirmStopActiveStream() {
  const ok = await dialogStore.confirm({
    title: 'Hentikan Stream Deploy?',
    description: 'Aliran output deploy akan dihentikan. Proses yang sedang berjalan di server mungkin tetap berlanjut sampai selesai.',
    confirmText: 'Hentikan',
    cancelText: 'Batal',
    isDestructive: true,
  });
  if (!ok) return;
  await stopActiveStream();
}

async function stopActiveStream() {
  const sid = activeStreamId;
  activeStreamId = '';
  if (unlistenChunk) { unlistenChunk(); unlistenChunk = null; }
  if (unlistenEnd) { unlistenEnd(); unlistenEnd = null; }
  if (sid) {
    await tauriBridge.sshStopLogStream(sid).catch(() => {});
  }
  isRunning.value = false;
}

async function runStreamedScript(action: 'deploy' | 'rollback', scriptText: string, profile: DeployProfile) {
  await stopActiveStream();
  const seq = ++streamSeq;
  const startedAt = new Date().toISOString();
  const startMs = Date.now();
  let prevCommit = '';
  let newCommit = '';
  let healthStatus: number | undefined;
  let sawOk = false;
  let exitCode: number | null = null;
  let failedStep = '';
  let exitTail = '';

  const markerParser = createDeployMarkerParser();
  const applyEvents = (events: StepMarkerEvent[]) => {
    for (const ev of events) {
      if (ev.type === 'prev_commit' && ev.value) prevCommit = ev.value;
      if (ev.type === 'new_commit' && ev.value) newCommit = ev.value;
      if (ev.type === 'health' && ev.value) healthStatus = Number(ev.value);
      if (ev.type === 'ok') sawOk = true;
      if (ev.type === 'start' && ev.stepId) {
        stepStates.value = { ...stepStates.value, [ev.stepId]: 'running' };
      }
      if (ev.type === 'done' && ev.stepId) {
        const ok = ev.exitCode === 0;
        stepStates.value = { ...stepStates.value, [ev.stepId]: ok ? 'ok' : 'fail' };
        if (!ok) failedStep = ev.stepId;
      }
    }
  };

  rawLogBuffer = '';
  renderedLog.value = '';
  stepStates.value = {};
  isRunning.value = true;
  innerTab.value = 'pipeline';

  const nonce = createSafeNonce('dep');
  const wrappedCmd = buildStreamedDeployWrapper(scriptText, nonce);
  const exitRe = new RegExp(`__BOBA_EXIT_${nonce}:(\\d+)__`, 'g');

  try {
    const sid = await tauriBridge.sshStartLogStream(props.sessionId, wrappedCmd, `deploy:${profile.name}`);
    if (seq !== streamSeq) {
      await tauriBridge.sshStopLogStream(sid).catch(() => {});
      return;
    }
    activeStreamId = sid;

    unlistenChunk = await tauriBridge.onLogStreamChunk(sid, (chunk) => {
      if (seq !== streamSeq) return;
      const combinedExit = `${exitTail}${chunk}`;
      const match = combinedExit.match(new RegExp(`__BOBA_EXIT_${nonce}:(\\d+)__`));
      if (match) exitCode = Number(match[1]);
      exitTail = combinedExit.slice(-80);
      const clean = chunk.replace(exitRe, '');
      appendLog(clean);
      applyEvents(markerParser.push(chunk));
    });

    unlistenEnd = await tauriBridge.onLogStreamEnded(sid, async () => {
      if (seq !== streamSeq) return;
      applyEvents(markerParser.flush());
      await stopActiveStream();
      const succeeded = sawOk && (exitCode === null || exitCode === 0);
      const finishedAt = new Date().toISOString();
      await saveHistoryItem({
        id: `dh_${Date.now().toString(36)}`,
        profileId: profile.id,
        action,
        prevCommit,
        newCommit,
        status: succeeded ? 'success' : 'failed',
        startedAt,
        finishedAt,
        durationSec: Math.max(0, Math.round((Date.now() - startMs) / 1000)),
        healthStatus,
        failedStep: failedStep || undefined,
        logTail: rawLogBuffer.slice(-1500),
      });
      dialogStore.showToast(
        succeeded ? `${action === 'rollback' ? 'Rollback' : 'Deploy'} "${profile.name}" selesai sukses.` : `${action} gagal. Cek output log.`,
        succeeded ? 'success' : 'error',
      );
    });
  } catch (err: any) {
    if (seq !== streamSeq) return;
    isRunning.value = false;
    dialogStore.showToast(`Gagal memulai stream deploy: ${err}`, 'error');
  }
}

async function startDeploy() {
  if (!activeProfile.value) return;
  const targetId = activeProfile.value.id;
  await runPreflight();
  if (!props.isOpen || activeProfile.value?.id !== targetId) return;
  if (preflight.value?.isDirty) {
    const proceed = await dialogStore.confirm({
      title: 'Working Tree Kotor Terdeteksi!',
      description: `Ada ${preflight.value.dirtyFiles.length} file lokal yang belum di-commit. Tetap lanjutkan deploy?`,
      confirmText: 'Tetap Deploy',
      isDestructive: true,
    });
    if (!proceed || !props.isOpen || activeProfile.value?.id !== targetId) return;
  }
  const ok = await dialogStore.confirm({
    title: `Deploy "${activeProfile.value.name}"?`,
    description: `Branch ${activeProfile.value.branch} · ${enabledSteps.value.length} step aktif di ${activeProfile.value.app_path}.`,
    confirmText: 'Mulai Deploy',
  });
  if (!ok || !props.isOpen || activeProfile.value?.id !== targetId) return;
  const script = buildDeployScript(activeProfile.value);
  await runStreamedScript('deploy', script, activeProfile.value);
}

function promptRollback(sha: string) {
  rollbackAckDb.value = false;
  rollbackTargetSha.value = sha;
}

async function executeRollback() {
  if (!activeProfile.value || !rollbackTargetSha.value || !rollbackAckDb.value) return;
  const sha = rollbackTargetSha.value;
  rollbackTargetSha.value = '';
  const script = buildRollbackScript(activeProfile.value, sha, activeProfile.value.steps);
  await runStreamedScript('rollback', script, activeProfile.value);
}

function stepBorderClass(stepId: string): string {
  const safeId = stepId.replace(/[^a-zA-Z0-9_-]/g, '_');
  const st = stepStates.value[safeId];
  if (st === 'ok') return 'border-emerald-700/60';
  if (st === 'fail') return 'border-rose-700/70';
  if (st === 'running') return 'border-indigo-500';
  return 'border-[#20293e]';
}

function stepDotClass(stepId: string): string {
  const safeId = stepId.replace(/[^a-zA-Z0-9_-]/g, '_');
  const st = stepStates.value[safeId];
  if (st === 'ok') return 'bg-emerald-600 text-white';
  if (st === 'fail') return 'bg-rose-600 text-white';
  if (st === 'running') return 'bg-indigo-600 text-white animate-pulse';
  return 'bg-[#1c2436] text-slate-400';
}

function stepStatusText(stepId: string): string {
  const safeId = stepId.replace(/[^a-zA-Z0-9_-]/g, '_');
  const st = stepStates.value[safeId];
  if (st === 'ok') return 'OK';
  if (st === 'fail') return 'GAGAL';
  if (st === 'running') return 'Jalan...';
  return 'Menunggu';
}

async function copyLog() {
  try {
    await navigator.clipboard.writeText(rawLogBuffer);
    dialogStore.showToast('Log deploy disalin.', 'success');
  } catch {
    dialogStore.showToast('Gagal menyalin log.', 'error');
  }
}

async function analyzeLogWithAi() {
  if (!renderedLog.value) return;
  const safe = sanitizeLogsForAi(renderedLog.value.slice(-4000));
  aiStore.openDrawer(props.sessionId);
  await aiStore.sendMessage(`Analisa error deploy dari profil ${activeProfile.value?.name || ''} berikut dan berikan solusi:\n\n\`\`\`text\n${safe}\n\`\`\``);
}

async function handleClose() {
  if (isRunning.value) {
    const ok = await dialogStore.confirm({
      title: 'Hentikan Stream Deploy?',
      description: 'Proses deploy sedang berjalan. Menutup jendela akan menghentikan pembacaan stream live di aplikasi.',
      confirmText: 'Tetap Tutup',
      isDestructive: true,
    });
    if (!ok) return;
  }
  void stopActiveStream();
  emit('close');
}

function handleKeydown(e: KeyboardEvent) {
  if (!props.isOpen || dialogStore.isOpen) return;
  if (e.key === 'Escape') {
    e.stopPropagation();
    if (rollbackTargetSha.value) {
      rollbackTargetSha.value = '';
      return;
    }
    if (isFormOpen.value) {
      if (formModalRef.value?.requestClose) {
        void formModalRef.value.requestClose();
      } else {
        isFormOpen.value = false;
      }
      return;
    }
    void handleClose();
  }
}

watch(
  () => props.isOpen,
  (val) => {
    if (val) {
      void loadHistory();
      if (!selectedProfileId.value && sessionProfiles.value.length > 0) {
        selectedProfileId.value = sessionProfiles.value[0]!.id;
      }
    } else {
      void stopActiveStream();
    }
  },
  { immediate: true },
);

onMounted(() => window.addEventListener('keydown', handleKeydown));
onUnmounted(() => {
  if (logFlushTimer) clearTimeout(logFlushTimer);
  void stopActiveStream();
  window.removeEventListener('keydown', handleKeydown);
});
</script>
