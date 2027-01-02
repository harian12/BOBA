<template>
  <Teleport to="body">
    <div
      v-if="isOpen"
      class="fixed inset-0 z-[70] flex items-center justify-center bg-black/75 backdrop-blur-sm p-2 sm:p-4"
      @click.self="handleClose"
    >
      <div
        class="bg-[#12151e] border border-[#262c3d] rounded-xl shadow-2xl w-full max-w-6xl h-[90vh] flex flex-col overflow-hidden text-slate-200 select-none"
        @click.stop
      >
        <!-- Header -->
        <header class="bg-[#141824] border-b border-[#262c3d] px-4 py-3 flex items-center justify-between gap-3 shrink-0">
          <div class="flex items-center gap-3 min-w-0">
            <div class="w-9 h-9 rounded-lg bg-cyan-950/60 border border-cyan-600/40 text-cyan-300 flex items-center justify-center shrink-0">
              <Icon icon="lucide:terminal-square" class="w-5 h-5" />
            </div>
            <div class="min-w-0">
              <div class="flex items-center gap-2">
                <h2 class="text-sm font-bold text-slate-100">Broadcast Command (Multi-Exec)</h2>
                <span class="px-2 py-0.5 rounded-full text-[10px] font-mono bg-cyan-950/60 text-cyan-300 border border-cyan-700/50">
                  {{ selectedIds.size }} server dipilih
                </span>
              </div>
              <p class="text-[11px] text-slate-400 truncate mt-0.5">
                Jalankan satu perintah non-interaktif ke banyak server secara paralel dengan batas konkurensi dan audit hasil per host.
              </p>
            </div>
          </div>
          <div class="flex items-center gap-2 shrink-0">
            <button
              @click="isGuideOpen = !isGuideOpen"
              :class="[
                'h-8 px-2.5 border rounded-lg text-xs font-medium inline-flex items-center gap-1.5 transition cursor-pointer',
                isGuideOpen
                  ? 'bg-cyan-600/20 border-cyan-500/60 text-cyan-200'
                  : 'bg-[#1e2333] hover:bg-[#282f45] border-[#2e374d] text-slate-300'
              ]"
            >
              <Icon icon="lucide:book-open" class="w-3.5 h-3.5" />
              <span class="hidden sm:inline">Panduan</span>
            </button>
            <button
              @click="handleClose"
              class="h-8 w-8 flex items-center justify-center text-slate-400 hover:text-rose-400 hover:bg-rose-500/15 rounded-lg transition cursor-pointer"
              title="Tutup (Esc)"
            >
              <Icon icon="lucide:x" class="w-4 h-4" />
            </button>
          </div>
        </header>

        <!-- Beginner Guide Panel -->
        <div
          v-if="isGuideOpen"
          class="bg-[#0e1320] border-b border-cyan-800/40 px-4 py-3 text-[11px] text-slate-300 grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-3 shrink-0"
        >
          <div class="bg-[#12192b] border border-[#22304c] rounded-lg p-2.5 space-y-1">
            <div class="font-semibold text-white">1. Cara Pakai (Langkah Cepat)</div>
            <p class="text-slate-400 leading-relaxed">
              Pilih server di panel kiri (atau pakai filter <strong>Tab Aktif</strong> / <strong>Online</strong>), ketik perintah atau sisipkan dari Snippet Vault, lalu jalankan dan periksa output serta status exit tiap host.
            </p>
          </div>
          <div class="bg-[#12192b] border border-[#22304c] rounded-lg p-2.5 space-y-1">
            <div class="font-semibold text-cyan-300">2. Selalu Pakai Flag Non-Interaktif</div>
            <p class="text-slate-400 leading-relaxed">
              Broadcast memakai channel <code class="font-mono text-slate-200">exec</code> terisolasi (bukan PTY interaktif). Tambahkan flag seperti <code class="font-mono text-amber-300">-y</code> atau <code class="font-mono text-amber-300">DEBIAN_FRONTEND=noninteractive</code> agar perintah tidak menggantung menunggu konfirmasi.
            </p>
          </div>
          <div class="bg-[#12192b] border border-[#22304c] rounded-lg p-2.5 space-y-1">
            <div class="font-semibold text-amber-300">3. Sudo Aman Lewat Stdin</div>
            <p class="text-slate-400 leading-relaxed">
              Jika mengaktifkan mode sudo, password hanya dikirim lewat stdin (<code class="font-mono text-slate-200">sudo -S -p ''</code>), tidak disimpan di disk/log, dan otomatis dihapus saat modal ditutup.
            </p>
          </div>
          <div class="bg-[#12192b] border border-[#22304c] rounded-lg p-2.5 space-y-1">
            <div class="font-semibold text-rose-300">4. Proteksi Perintah Berisiko</div>
            <p class="text-slate-400 leading-relaxed">
              Perintah berbahaya (<code class="font-mono text-rose-200">rm -rf</code>, <code class="font-mono text-rose-200">reboot</code>, <code class="font-mono text-rose-200">ufw disable</code>, dll.) akan meminta ketik kata <code class="font-mono text-white">JALANKAN</code> sebelum dieksekusi ke banyak server.
            </p>
          </div>
        </div>

        <!-- Body -->
        <div class="flex-1 flex flex-col lg:flex-row min-h-0 overflow-hidden">
          <!-- Left: Server Selection -->
          <aside class="w-full lg:w-72 border-b lg:border-b-0 lg:border-r border-[#262c3d] bg-[#0e1119] flex flex-col min-h-[180px] lg:min-h-0 shrink-0">
            <div class="p-3 border-b border-[#1f2636] space-y-2">
              <input
                v-model="searchQuery"
                type="text"
                placeholder="Cari server..."
                class="w-full bg-[#151a27] border border-[#2a3349] rounded-lg px-2.5 py-1.5 text-xs text-slate-100 focus:outline-none focus:border-cyan-500"
              />
              <div class="flex flex-wrap gap-1">
                <button
                  @click="selectAllVisible"
                  class="px-2 py-0.5 rounded bg-[#1a2234] hover:bg-[#232d45] text-[10px] text-slate-300 cursor-pointer"
                >Semua</button>
                <button
                  @click="selectActiveTabsOnly"
                  class="px-2 py-0.5 rounded bg-[#1a2234] hover:bg-[#232d45] text-[10px] text-emerald-300 cursor-pointer"
                >Tab Aktif</button>
                <button
                  @click="selectOnlineOnly"
                  class="px-2 py-0.5 rounded bg-[#1a2234] hover:bg-[#232d45] text-[10px] text-cyan-300 cursor-pointer"
                >Online</button>
                <button
                  @click="selectedIds = new Set()"
                  class="px-2 py-0.5 rounded bg-[#1a2234] hover:bg-[#232d45] text-[10px] text-rose-300 cursor-pointer"
                >Kosongkan</button>
              </div>
              <select
                v-model="selectedFolderId"
                class="w-full bg-[#151a27] border border-[#2a3349] rounded-lg px-2 py-1 text-[11px] text-slate-300 focus:outline-none focus:border-cyan-500"
              >
                <option value="__all__">Semua Folder</option>
                <option value="__none__">Tanpa Folder</option>
                <option v-for="f in sessionFolders" :key="f.id" :value="f.id">{{ f.name }}</option>
              </select>
            </div>
            <div class="flex-1 overflow-y-auto p-2 space-y-1">
              <label
                v-for="s in filteredSessions"
                :key="s.id"
                class="flex items-start gap-2 p-2 rounded-lg hover:bg-[#181f30] cursor-pointer transition"
                :class="selectedIds.has(s.id) ? 'bg-cyan-950/30 border border-cyan-800/40' : 'border border-transparent'"
              >
                <input
                  type="checkbox"
                  :checked="selectedIds.has(s.id)"
                  @change="toggleTarget(s.id)"
                  class="mt-0.5 rounded bg-[#0c1018] border-[#33405c] text-cyan-500 focus:ring-0"
                />
                <div class="min-w-0 flex-1">
                  <div class="text-xs font-medium text-slate-100 truncate flex items-center gap-1.5">
                    <span
                      class="w-1.5 h-1.5 rounded-full shrink-0"
                      :class="isSessionTabConnected(s.id) ? 'bg-emerald-400' : (onlineSet.has(s.id) ? 'bg-cyan-400' : 'bg-slate-600')"
                    ></span>
                    <span class="truncate">{{ s.name || s.host }}</span>
                    <span v-if="s.jump_host_id" class="text-[9px] px-1 rounded bg-cyan-950/70 text-cyan-300 border border-cyan-800/50 shrink-0">JUMP</span>
                  </div>
                  <div class="text-[10px] font-mono text-slate-400 truncate">{{ s.username }}@{{ s.host }}:{{ s.port }}</div>
                </div>
              </label>
              <div v-if="filteredSessions.length === 0" class="text-center text-xs text-slate-500 py-6">
                Tidak ada server yang cocok.
              </div>
            </div>
          </aside>

          <!-- Right: Command Editor + Results -->
          <section class="flex-1 flex flex-col min-h-0 overflow-hidden">
            <!-- Editor & Controls -->
            <div class="p-3 sm:p-4 border-b border-[#262c3d] bg-[#131722] space-y-2.5 shrink-0">
              <div class="flex flex-wrap items-center justify-between gap-2">
                <label class="text-xs font-semibold text-slate-200">Perintah Shell</label>
                <div class="flex items-center gap-2">
                  <select
                    @change="applySnippet($event)"
                    class="bg-[#0e121c] border border-[#2a3349] rounded-lg px-2 py-1 text-[11px] text-slate-300 focus:outline-none focus:border-cyan-500 max-w-[220px]"
                  >
                    <option value="">Sisipkan dari Snippet Vault...</option>
                    <option v-for="snp in vaultStore.vault.snippets" :key="snp.id" :value="snp.id">
                      {{ snp.title }}
                    </option>
                  </select>
                </div>
              </div>

              <textarea
                v-model="commandText"
                rows="3"
                placeholder="Contoh: uname -r && df -h / | tail -n 1"
                class="w-full bg-[#0a0d14] border border-[#2a3349] focus:border-cyan-500 rounded-lg px-3 py-2 text-xs font-mono text-slate-100 focus:outline-none select-text resize-y"
              ></textarea>

              <!-- Risk Banner -->
              <div
                v-if="risk.level === 'danger'"
                class="bg-rose-950/50 border border-rose-700/70 rounded-lg p-2.5 text-xs text-rose-200 space-y-1.5"
              >
                <div class="font-bold flex items-center gap-1.5 text-rose-300">
                  <Icon icon="lucide:octagon-alert" class="w-4 h-4 shrink-0" />
                  <span>Peringatan: Perintah Berisiko Tinggi!</span>
                </div>
                <ul class="list-disc pl-5 text-[11px] text-rose-200/90 space-y-0.5">
                  <li v-for="(reason, i) in risk.reasons" :key="i">{{ reason }}</li>
                </ul>
                <div class="flex flex-wrap items-center gap-2 pt-1">
                  <span class="text-[11px] text-rose-200">Ketik <code class="font-mono font-bold text-white">JALANKAN</code> untuk mengonfirmasi:</span>
                  <input
                    v-model="confirmPhrase"
                    type="text"
                    placeholder="JALANKAN"
                    class="bg-[#1b0c12] border border-rose-600/60 rounded px-2 py-0.5 text-xs font-mono text-white w-32 focus:outline-none"
                  />
                </div>
              </div>
              <div
                v-else-if="risk.level === 'caution'"
                class="bg-amber-950/40 border border-amber-700/50 rounded-lg px-3 py-2 text-[11px] text-amber-200 flex items-start gap-2"
              >
                <Icon icon="lucide:triangle-alert" class="w-4 h-4 shrink-0 mt-0.5 text-amber-400" />
                <span>Perhatian: {{ risk.reasons.join(' ') }}</span>
              </div>

              <!-- Options Row -->
              <div class="flex flex-wrap items-center justify-between gap-2 text-[11px]">
                <div class="flex flex-wrap items-center gap-3">
                  <label class="flex items-center gap-1.5 text-slate-300">
                    <span>Konkurensi:</span>
                    <input
                      v-model.number="concurrency"
                      type="number"
                      min="1"
                      max="5"
                      class="w-12 bg-[#0c1018] border border-[#2a3349] rounded px-1.5 py-0.5 text-center font-mono text-slate-100"
                    />
                  </label>
                  <label class="flex items-center gap-1.5 text-slate-300">
                    <span>Timeout (d):</span>
                    <input
                      v-model.number="timeoutSecs"
                      type="number"
                      min="10"
                      max="300"
                      class="w-16 bg-[#0c1018] border border-[#2a3349] rounded px-1.5 py-0.5 text-center font-mono text-slate-100"
                    />
                  </label>
                  <label class="flex items-center gap-1.5 text-slate-300 cursor-pointer">
                    <input type="checkbox" v-model="stopOnError" class="rounded bg-[#0c1018] border-[#33405c] text-cyan-500" />
                    <span>Stop saat error</span>
                  </label>
                  <label class="flex items-center gap-1.5 text-slate-300 cursor-pointer">
                    <input type="checkbox" v-model="useSudo" class="rounded bg-[#0c1018] border-[#33405c] text-amber-500" />
                    <span>sudo</span>
                  </label>
                  <input
                    v-if="useSudo"
                    v-model="sudoPass"
                    type="password"
                    autocomplete="off"
                    placeholder="Password sudo (opsional)"
                    class="w-40 bg-[#0c1018] border border-[#2a3349] rounded px-2 py-0.5 text-[11px] font-mono text-slate-100 focus:outline-none focus:border-amber-500"
                  />
                </div>

                <div class="flex items-center gap-2">
                  <button
                    v-if="isRunning"
                    @click="cancelRemaining"
                    class="px-3 py-1.5 bg-rose-900/70 hover:bg-rose-800 border border-rose-700 text-rose-100 rounded-lg text-xs font-medium inline-flex items-center gap-1.5 cursor-pointer"
                  >
                    <Icon icon="lucide:square" class="w-3.5 h-3.5" />
                    <span>Batalkan Sisa</span>
                  </button>
                  <button
                    v-else
                    @click="runBroadcast(false)"
                    :disabled="!canRun"
                    class="px-3.5 py-1.5 bg-cyan-600 hover:bg-cyan-500 disabled:opacity-40 text-white rounded-lg text-xs font-semibold inline-flex items-center gap-1.5 transition cursor-pointer"
                  >
                    <Icon icon="lucide:play" class="w-3.5 h-3.5" />
                    <span>Jalankan ke {{ selectedIds.size }} Server</span>
                  </button>
                </div>
              </div>
            </div>

            <!-- Results Toolbar & List -->
            <div class="px-4 py-2 border-b border-[#202738] bg-[#0f131d] flex flex-wrap items-center justify-between gap-2 shrink-0 text-[11px]">
              <div class="flex items-center gap-2 flex-wrap">
                <span class="font-mono text-slate-300">
                  Progress: <strong class="text-white">{{ doneCount }}/{{ results.length }}</strong>
                </span>
                <div class="flex items-center gap-1">
                  <button
                    v-for="f in resultFilterOptions"
                    :key="f.value"
                    @click="resultFilter = f.value"
                    :class="[
                      'px-2 py-0.5 rounded border transition cursor-pointer',
                      resultFilter === f.value
                        ? 'bg-cyan-950/60 border-cyan-500/60 text-cyan-200'
                        : 'bg-[#161c2a] border-[#252f45] text-slate-400 hover:text-slate-200'
                    ]"
                  >{{ f.label }}</button>
                </div>
              </div>
              <div class="flex items-center gap-2">
                <button
                  v-if="failedCount > 0 && !isRunning"
                  @click="runBroadcast(true)"
                  class="px-2.5 py-1 rounded bg-amber-950/60 hover:bg-amber-900/70 border border-amber-700/60 text-amber-200 inline-flex items-center gap-1 cursor-pointer"
                >
                  <Icon icon="lucide:rotate-cw" class="w-3 h-3" />
                  <span>Ulangi yang Gagal ({{ failedCount }})</span>
                </button>
                <button
                  v-if="results.length > 0"
                  @click="copyMarkdownReport"
                  class="px-2.5 py-1 rounded bg-[#182032] hover:bg-[#222c44] border border-[#2a344c] text-slate-200 inline-flex items-center gap-1 cursor-pointer"
                >
                  <Icon icon="lucide:file-down" class="w-3 h-3" />
                  <span>Salin Laporan (.md)</span>
                </button>
              </div>
            </div>

            <div class="flex-1 overflow-y-auto p-3 space-y-2 bg-[#0b0e15]">
              <div v-if="results.length === 0" class="h-full flex flex-col items-center justify-center text-slate-500 text-xs py-10 space-y-2">
                <Icon icon="lucide:terminal" class="w-8 h-8 opacity-40" />
                <span>Pilih server di kiri, tulis perintah, lalu klik Jalankan.</span>
              </div>

              <div
                v-for="r in filteredResults"
                :key="r.sessionId"
                class="border rounded-lg overflow-hidden bg-[#111520]"
                :class="resultBorderClass(r.status)"
              >
                <button
                  @click="toggleExpand(r.sessionId)"
                  class="w-full px-3 py-2 flex items-center justify-between gap-2 text-left hover:bg-[#171c2b] transition cursor-pointer"
                >
                  <div class="flex items-center gap-2 min-w-0">
                    <span class="px-1.5 py-0.5 rounded text-[10px] font-mono uppercase shrink-0" :class="resultBadgeClass(r.status)">
                      {{ r.status }}
                    </span>
                    <span class="text-xs font-semibold text-slate-100 truncate">{{ r.name }}</span>
                    <span class="text-[10px] font-mono text-slate-400 truncate">{{ r.host }}</span>
                  </div>
                  <div class="flex items-center gap-2 shrink-0 text-[10px] font-mono text-slate-400">
                    <span v-if="r.exitCode !== undefined">exit {{ r.exitCode }}</span>
                    <span v-if="r.durationMs !== undefined">{{ r.durationMs }} ms</span>
                    <Icon :icon="expandedIds.has(r.sessionId) ? 'lucide:chevron-up' : 'lucide:chevron-down'" class="w-3.5 h-3.5" />
                  </div>
                </button>

                <div v-if="expandedIds.has(r.sessionId)" class="border-t border-[#1e2638] bg-[#080b11] p-3 space-y-2 select-text">
                  <div class="flex justify-end">
                    <button
                      @click="copySingleOutput(r)"
                      class="px-2 py-0.5 text-[10px] rounded bg-[#161c2a] hover:bg-[#20293d] text-slate-300 border border-[#28334a] cursor-pointer"
                    >Salin output</button>
                  </div>
                  <p v-if="r.error" class="text-xs text-rose-300 font-mono">{{ r.error }}</p>
                  <pre v-if="r.stdout" class="text-[11px] font-mono text-slate-200 whitespace-pre-wrap break-all max-h-64 overflow-y-auto">{{ r.stdout }}</pre>
                  <pre v-if="r.stderr" class="text-[11px] font-mono text-amber-300/90 whitespace-pre-wrap break-all max-h-40 overflow-y-auto border-t border-[#1d2433] pt-2">{{ r.stderr }}</pre>
                  <p v-if="!r.stdout && !r.stderr && !r.error" class="text-[11px] text-slate-500 italic">(tidak ada output)</p>
                </div>
              </div>
            </div>
          </section>
        </div>
      </div>
    </div>
  </Teleport>
</template>

<script setup lang="ts">
import { ref, computed, watch, onMounted, onUnmounted } from 'vue';
import { Icon } from '@iconify/vue';
import { useVaultStore } from '../stores/vaultStore.js';
import { useSessionStore } from '../stores/sessionStore.js';
import { useDialogStore } from '../stores/dialogStore.js';
import { tauriBridge } from '../services/tauriBridge.js';
import { shellQuote } from '../utils/shellSafe.js';
import {
  resolveJumpChain,
  runWithConcurrency,
  classifyBroadcastRisk,
  formatBroadcastMarkdownReport,
  type BroadcastTargetResult,
} from '../utils/fleetManager.js';

const props = defineProps<{
  isOpen: boolean;
  initialSelectedIds?: string[];
  onlineSessionIds?: string[];
}>();

const emit = defineEmits(['close']);
const vaultStore = useVaultStore();
const sessionStore = useSessionStore();
const dialogStore = useDialogStore();

const isGuideOpen = ref(false);
const searchQuery = ref('');
const selectedFolderId = ref('__all__');
const selectedIds = ref<Set<string>>(new Set());
const commandText = ref('');
const confirmPhrase = ref('');
const concurrency = ref(3);
const timeoutSecs = ref(30);
const stopOnError = ref(false);
const useSudo = ref(false);
const sudoPass = ref('');

const isRunning = ref(false);
const cancelRequested = ref(false);
let runSeq = 0;

const results = ref<BroadcastTargetResult[]>([]);
const resultFilter = ref<'all' | 'success' | 'failed'>('all');
const expandedIds = ref<Set<string>>(new Set());

const resultFilterOptions = [
  { value: 'all' as const, label: 'Semua' },
  { value: 'success' as const, label: 'Sukses' },
  { value: 'failed' as const, label: 'Gagal' },
];

const onlineSet = computed(() => new Set(props.onlineSessionIds || []));
const sessionFolders = computed(() =>
  (vaultStore.vault.folders || []).filter((f) => f.type !== 'db'),
);

const filteredSessions = computed(() => {
  const q = searchQuery.value.trim().toLowerCase();
  return (vaultStore.vault.sessions || []).filter((s) => {
    if (selectedFolderId.value === '__none__' && s.folder_id) return false;
    if (
      selectedFolderId.value !== '__all__' &&
      selectedFolderId.value !== '__none__' &&
      s.folder_id !== selectedFolderId.value
    ) {
      return false;
    }
    if (!q) return true;
    return (
      (s.name || '').toLowerCase().includes(q) ||
      s.host.toLowerCase().includes(q) ||
      s.username.toLowerCase().includes(q)
    );
  });
});

const risk = computed(() => classifyBroadcastRisk(commandText.value));
const canRun = computed(() => {
  if (isRunning.value) return false;
  if (selectedIds.value.size === 0) return false;
  if (!commandText.value.trim()) return false;
  if (risk.value.requiresConfirmPhrase && confirmPhrase.value.trim() !== 'JALANKAN') return false;
  return true;
});

const doneCount = computed(() =>
  results.value.filter((r) => r.status !== 'queued' && r.status !== 'running').length,
);
const failedCount = computed(() =>
  results.value.filter((r) => r.status === 'error' || r.status === 'timeout' || r.status === 'cancelled').length,
);

const filteredResults = computed(() => {
  if (resultFilter.value === 'success') return results.value.filter((r) => r.status === 'success');
  if (resultFilter.value === 'failed') {
    return results.value.filter((r) => r.status === 'error' || r.status === 'timeout' || r.status === 'cancelled');
  }
  return results.value;
});

watch(
  () => props.isOpen,
  (val) => {
    if (val) {
      confirmPhrase.value = '';
      cancelRequested.value = false;
      const validIds = new Set((vaultStore.vault.sessions || []).map((s) => s.id));
      if (props.initialSelectedIds && props.initialSelectedIds.length > 0) {
        selectedIds.value = new Set(props.initialSelectedIds.filter((id) => validIds.has(id)));
      } else {
        selectedIds.value = new Set(Array.from(selectedIds.value).filter((id) => validIds.has(id)));
      }
    } else {
      cancelRequested.value = true;
      sudoPass.value = '';
      confirmPhrase.value = '';
    }
  },
  { immediate: true },
);

function isSessionTabConnected(sessionId: string): boolean {
  return sessionStore.tabs.some(
    (t) => t.type === 'terminal' && t.sessionConfig.id === sessionId && t.connected,
  );
}

function getActiveTabId(sessionId: string): string | null {
  const tab = sessionStore.tabs.find(
    (t) => t.type === 'terminal' && t.sessionConfig.id === sessionId && t.connected,
  );
  return tab ? tab.id : null;
}

function toggleTarget(id: string) {
  const next = new Set(selectedIds.value);
  if (next.has(id)) next.delete(id);
  else next.add(id);
  selectedIds.value = next;
}

function selectAllVisible() {
  const next = new Set(selectedIds.value);
  for (const s of filteredSessions.value) next.add(s.id);
  selectedIds.value = next;
}

function selectActiveTabsOnly() {
  selectedIds.value = new Set(
    (vaultStore.vault.sessions || [])
      .filter((s) => isSessionTabConnected(s.id))
      .map((s) => s.id),
  );
}

function selectOnlineOnly() {
  selectedIds.value = new Set(
    (vaultStore.vault.sessions || [])
      .filter((s) => onlineSet.value.has(s.id) || isSessionTabConnected(s.id))
      .map((s) => s.id),
  );
}

function applySnippet(ev: Event) {
  const el = ev.target as HTMLSelectElement;
  const id = el.value;
  if (!id) return;
  const snp = (vaultStore.vault.snippets || []).find((x) => x.id === id);
  if (snp) {
    commandText.value = snp.command.trim();
  }
  el.value = '';
}

function toggleExpand(id: string) {
  const next = new Set(expandedIds.value);
  if (next.has(id)) next.delete(id);
  else next.add(id);
  expandedIds.value = next;
}

function resultBadgeClass(status: BroadcastTargetResult['status']): string {
  if (status === 'success') return 'bg-emerald-950/70 text-emerald-300 border border-emerald-700/50';
  if (status === 'error' || status === 'timeout') return 'bg-rose-950/70 text-rose-300 border border-rose-700/50';
  if (status === 'running') return 'bg-cyan-950/70 text-cyan-300 border border-cyan-700/50';
  if (status === 'cancelled') return 'bg-amber-950/70 text-amber-300 border border-amber-700/50';
  return 'bg-slate-800/70 text-slate-300 border border-slate-700';
}

function resultBorderClass(status: BroadcastTargetResult['status']): string {
  if (status === 'success') return 'border-emerald-800/40';
  if (status === 'error' || status === 'timeout') return 'border-rose-800/50';
  if (status === 'running') return 'border-cyan-700/60';
  return 'border-[#232b3d]';
}

function buildRemoteCommand(rawCmd: string): { cmd: string; stdin: string | null } {
  if (!useSudo.value) {
    return { cmd: rawCmd, stdin: null };
  }
  if (sudoPass.value.length > 0) {
    return {
      cmd: `sudo -S -p '' sh -c ${shellQuote(rawCmd)}`,
      stdin: `${sudoPass.value}\n`,
    };
  }
  return {
    cmd: `sudo -n sh -c ${shellQuote(rawCmd)}`,
    stdin: null,
  };
}

function cancelRemaining() {
  cancelRequested.value = true;
}

async function runBroadcast(retryFailedOnly: boolean) {
  const rawCmd = commandText.value.trim();
  if (!rawCmd) return;
  if (risk.value.requiresConfirmPhrase && confirmPhrase.value.trim() !== 'JALANKAN') {
    dialogStore.showToast('Ketik JALANKAN untuk mengonfirmasi perintah berisiko tinggi.', 'warning');
    return;
  }

  const targetIds = retryFailedOnly
    ? results.value
        .filter((r) => r.status === 'error' || r.status === 'timeout' || r.status === 'cancelled')
        .map((r) => r.sessionId)
    : Array.from(selectedIds.value);

  const sessions = targetIds
    .map((id) => vaultStore.vault.sessions.find((s) => s.id === id))
    .filter((s): s is NonNullable<typeof s> => !!s);

  if (sessions.length === 0) return;

  if (!risk.value.requiresConfirmPhrase) {
    const preview = rawCmd.length > 140 ? `${rawCmd.slice(0, 140)}...` : rawCmd;
    const ok = await dialogStore.confirm({
      title: retryFailedOnly
        ? `Ulangi perintah ke ${sessions.length} server yang gagal?`
        : `Jalankan perintah ke ${sessions.length} server?`,
      description: `Perintah akan dijalankan serentak:\n${preview}`,
      confirmText: retryFailedOnly ? 'Ulangi' : 'Jalankan',
      cancelText: 'Batal',
      isDestructive: risk.value.level === 'caution',
    });
    if (!ok) return;
  }

  const seq = ++runSeq;
  isRunning.value = true;
  cancelRequested.value = false;

  const initial: BroadcastTargetResult[] = sessions.map((s) => ({
    sessionId: s.id,
    name: s.name || s.host,
    host: `${s.username}@${s.host}:${s.port}`,
    status: 'queued',
    stdout: '',
  }));
  results.value = initial;
  expandedIds.value = new Set(sessions.length <= 5 ? sessions.map((s) => s.id) : []);

  const { cmd, stdin } = buildRemoteCommand(rawCmd);
  const cappedConcurrency = Math.max(1, Math.min(5, Number(concurrency.value) || 3));
  const cappedTimeout = Math.max(10, Math.min(300, Number(timeoutSecs.value) || 30));

  try {
    await runWithConcurrency(
      sessions,
      {
        concurrency: cappedConcurrency,
        perBucketMax: 2,
        getBucketKey: (s) => s.jump_host_id || null,
        isCancelled: () => cancelRequested.value || seq !== runSeq,
        stopOnError: stopOnError.value,
        onErrorItem: (r: BroadcastTargetResult) => r.status === 'error' || r.status === 'timeout',
      },
      async (session, idx) => {
        if (cancelRequested.value || seq !== runSeq) {
          const cancelled: BroadcastTargetResult = {
            ...initial[idx]!,
            status: 'cancelled',
          };
          results.value[idx] = cancelled;
          return cancelled;
        }
        results.value[idx] = { ...results.value[idx]!, status: 'running' };

        try {
          const jumpRes = resolveJumpChain(
            session,
            vaultStore.vault.sessions,
            vaultStore.vault.keys,
          );
          if (jumpRes.error) {
            throw new Error(jumpRes.error);
          }

          let keyItem = undefined;
          if (session.auth_type === 'key' && session.key_id) {
            keyItem = vaultStore.vault.keys.find((k) => k.id === session.key_id);
            if (!keyItem) throw new Error('SSH Key sesi tidak ditemukan di Vault.');
          }

          const execRes = await tauriBridge.sshExecEphemeral({
            activeSessionId: getActiveTabId(session.id),
            host: session.host,
            port: session.port,
            username: session.username,
            password: session.auth_type === 'password' ? session.password || null : null,
            privateKey: keyItem?.private_key || null,
            passphrase: keyItem?.passphrase || null,
            jumpHops: jumpRes.hops,
            command: cmd,
            stdinData: stdin,
            timeoutSecs: cappedTimeout,
          });

          if (seq !== runSeq) return results.value[idx]!;
          const finalRes: BroadcastTargetResult = {
            sessionId: session.id,
            name: session.name || session.host,
            host: `${session.username}@${session.host}:${session.port}`,
            status: execRes.timed_out ? 'timeout' : (execRes.exit_code === 0 ? 'success' : 'error'),
            exitCode: execRes.exit_code,
            stdout: execRes.stdout,
            stderr: execRes.stderr,
            durationMs: execRes.duration_ms,
            error: execRes.timed_out ? execRes.stderr : (execRes.exit_code !== 0 ? `Exit code ${execRes.exit_code}` : undefined),
          };
          results.value[idx] = finalRes;
          if (finalRes.status !== 'success') {
            const nextExp = new Set(expandedIds.value);
            nextExp.add(session.id);
            expandedIds.value = nextExp;
          }
          return finalRes;
        } catch (err: any) {
          if (seq !== runSeq) return results.value[idx]!;
          const errRes: BroadcastTargetResult = {
            sessionId: session.id,
            name: session.name || session.host,
            host: `${session.username}@${session.host}:${session.port}`,
            status: 'error',
            stdout: '',
            error: String(err),
          };
          results.value[idx] = errRes;
          const nextExp = new Set(expandedIds.value);
          nextExp.add(session.id);
          expandedIds.value = nextExp;
          return errRes;
        }
      },
    );

    if (seq === runSeq) {
      for (let i = 0; i < results.value.length; i++) {
        if (results.value[i]?.status === 'queued') {
          results.value[i] = { ...results.value[i]!, status: 'cancelled' };
        }
      }
      const ok = results.value.filter((r) => r.status === 'success').length;
      dialogStore.showToast(`Broadcast selesai: ${ok}/${results.value.length} server sukses.`, ok === results.value.length ? 'success' : 'warning');
    }
  } finally {
    if (seq === runSeq) isRunning.value = false;
  }
}

async function copyMarkdownReport() {
  try {
    const md = formatBroadcastMarkdownReport(commandText.value, results.value);
    await navigator.clipboard.writeText(md);
    dialogStore.showToast('Laporan Markdown disalin ke clipboard.', 'success');
  } catch {
    dialogStore.showToast('Gagal menyalin laporan.', 'error');
  }
}

async function copySingleOutput(r: BroadcastTargetResult) {
  try {
    const content = [r.stdout, r.stderr].filter(Boolean).join('\n--- STDERR ---\n') || r.error || '';
    await navigator.clipboard.writeText(content);
    dialogStore.showToast(`Output ${r.name} disalin.`, 'success');
  } catch {
    dialogStore.showToast('Gagal menyalin output.', 'error');
  }
}

function handleClose() {
  cancelRequested.value = true;
  sudoPass.value = '';
  emit('close');
}

function handleKeydown(e: KeyboardEvent) {
  if (!props.isOpen || dialogStore.isOpen) return;
  if (e.key === 'Escape') {
    e.stopPropagation();
    handleClose();
  }
}

onMounted(() => window.addEventListener('keydown', handleKeydown));
onUnmounted(() => {
  cancelRequested.value = true;
  sudoPass.value = '';
  window.removeEventListener('keydown', handleKeydown);
});
</script>
