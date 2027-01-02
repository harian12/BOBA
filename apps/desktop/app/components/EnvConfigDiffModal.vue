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
      <!-- Header -->
      <header class="bg-[#141824] border-b border-[#262c3d] px-4 py-3 flex flex-wrap items-center justify-between gap-3 shrink-0">
        <div class="flex items-center gap-3 min-w-0">
          <div class="w-9 h-9 rounded-lg bg-teal-950/60 border border-teal-600/40 text-teal-300 flex items-center justify-center shrink-0">
            <Icon icon="lucide:file-diff" class="w-5 h-5" />
          </div>
          <div class="min-w-0">
            <div class="flex items-center gap-2 flex-wrap">
              <h2 class="text-sm font-bold text-slate-100">Env &amp; Config Diff Terenkripsi</h2>
              <span
                class="px-2 py-0.5 rounded-full text-[10px] font-mono border"
                :class="valuesRevealed ? 'bg-amber-950/70 border-amber-700/60 text-amber-300' : 'bg-emerald-950/60 border-emerald-700/50 text-emerald-300'"
              >
                {{ valuesRevealed ? 'Mode Terbuka' : 'Safe Mode (Masked)' }}
              </span>
            </div>
            <p class="text-[11px] text-slate-400 font-mono truncate mt-0.5">{{ hostTitle }}</p>
          </div>
        </div>
        <div class="flex flex-wrap items-center gap-2">
          <label class="inline-flex items-center gap-1.5 text-xs text-slate-300 cursor-pointer">
            <input type="checkbox" v-model="useSudo" class="rounded bg-[#0c1018] border-[#33405c] text-amber-500" />
            <span>sudo</span>
          </label>
          <input
            v-if="useSudo"
            v-model="sudoPass"
            type="password"
            autocomplete="off"
            placeholder="Password sudo"
            class="w-32 bg-[#161c2a] border border-[#2a334a] rounded-lg px-2 py-1 text-[11px] font-mono"
          />
          <button
            @click="handleToggleReveal"
            class="h-8 px-2.5 rounded-lg border text-xs font-medium inline-flex items-center gap-1.5 cursor-pointer"
            :class="valuesRevealed ? 'bg-amber-950/60 border-amber-600/60 text-amber-200' : 'bg-[#1e2333] border-[#2e374d] text-slate-200'"
          >
            <Icon :icon="valuesRevealed ? 'lucide:eye-off' : 'lucide:lock-open'" class="w-3.5 h-3.5" />
            <span>{{ valuesRevealed ? 'Masking' : 'Buka Nilai' }}</span>
          </button>
          <button
            @click="isGuideOpen = !isGuideOpen"
            :class="['h-8 px-2.5 border rounded-lg text-xs inline-flex items-center gap-1.5 cursor-pointer', isGuideOpen ? 'bg-teal-600/20 border-teal-500/60 text-teal-200' : 'bg-[#1e2333] border-[#2e374d] text-slate-300']"
          >
            <Icon icon="lucide:book-open" class="w-3.5 h-3.5" />
            <span>Panduan</span>
          </button>
          <button @click="handleClose" class="h-8 w-8 flex items-center justify-center text-slate-400 hover:text-rose-400 hover:bg-rose-500/15 rounded-lg cursor-pointer">
            <Icon icon="lucide:x" class="w-4 h-4" />
          </button>
        </div>
      </header>

      <EnvGuidePanel v-if="isGuideOpen" />

      <div class="flex-1 flex flex-col md:flex-row min-h-0 overflow-hidden">
        <!-- Left: Detected Files & Vault Snapshots -->
        <aside class="w-full md:w-72 border-b md:border-b-0 md:border-r border-[#262c3d] bg-[#0e1119] flex flex-col min-h-[160px] shrink-0">
          <div class="p-3 border-b border-[#1f2638] space-y-2">
            <label class="block text-[10px] uppercase tracking-wider text-slate-400">Path File .env atau Folder Proyek</label>
            <div class="flex gap-1.5">
              <input
                v-model="remotePathInput"
                placeholder="/var/www/app/.env"
                @keyup.enter="loadRemoteEnv(remotePathInput)"
                title="Ketik path lengkap file .env lalu klik Baca, atau ketik folder proyek lalu klik Scan"
                class="flex-1 bg-[#151a27] border border-[#2a334a] rounded-lg px-2 py-1 text-[11px] font-mono text-slate-100"
              />
              <button @click="loadRemoteEnv(remotePathInput)" :disabled="isLoading" class="px-2.5 py-1 rounded-lg bg-teal-600 hover:bg-teal-500 disabled:opacity-50 text-white text-[11px] font-semibold cursor-pointer">
                {{ isLoading ? '...' : 'Baca' }}
              </button>
            </div>
            <div class="flex items-center justify-between gap-2">
              <select v-model="environment" class="flex-1 bg-[#151a27] border border-[#2a334a] rounded px-2 py-1 text-[11px] text-slate-200">
                <option value="production">Environment: production</option>
                <option value="staging">Environment: staging</option>
                <option value="development">Environment: development</option>
                <option value="other">Environment: other</option>
              </select>
              <button @click="detectEnvFiles()" :disabled="isDetecting" class="px-2 py-1 rounded bg-[#182135] hover:bg-[#22304c] disabled:opacity-50 text-[10px] text-cyan-300 cursor-pointer">
                {{ isDetecting ? 'Scan...' : 'Scan' }}
              </button>
            </div>
          </div>

          <div class="flex-1 overflow-y-auto p-2 space-y-3">
            <div>
              <div class="text-[10px] uppercase tracking-wider text-slate-400 px-2 mb-1">
                File Terdeteksi di Server ({{ detectedPaths.length }})
              </div>
              <div v-if="isDetecting" class="flex items-center gap-2 text-[11px] text-cyan-300 px-2 py-2">
                <Icon icon="lucide:loader-2" class="w-3.5 h-3.5 animate-spin shrink-0" />
                <span>Memindai file .env...</span>
              </div>
              <template v-else-if="detectedPaths.length > 0">
                <button
                  v-for="p in detectedPaths"
                  :key="p"
                  @click="loadRemoteEnv(p)"
                  class="w-full text-left px-2 py-1.5 rounded text-[11px] font-mono truncate hover:bg-[#182032] cursor-pointer"
                  :class="activePath === p ? 'bg-teal-950/50 text-teal-200 border border-teal-800/50' : 'text-slate-300'"
                >{{ p }}</button>
              </template>
              <div v-else-if="scanError" class="text-[11px] text-rose-300 bg-rose-950/30 border border-rose-800/40 rounded-lg px-2.5 py-2 leading-relaxed">
                Gagal memindai: {{ scanError }}
              </div>
              <div v-else-if="hasScanned" class="text-[11px] text-slate-400 bg-[#121725] border border-[#1f293f] rounded-lg px-2.5 py-2 leading-relaxed space-y-1">
                <div class="font-medium text-slate-300">Belum ada file .env ditemukan.</div>
                <div>Area scan: <span class="font-mono text-[10px] text-slate-300">{{ lastScanSummary }}</span> (kedalaman 4).</div>
                <div>Ketik folder proyek di kotak atas lalu klik <strong class="text-cyan-300">Scan</strong>, atau ketik path lengkap file (mis. <code class="font-mono text-slate-200">/path/app/.env</code>) lalu klik <strong class="text-teal-300">Baca</strong>.</div>
              </div>
              <div v-else class="text-[11px] text-slate-500 px-2 leading-relaxed">Klik Scan atau ketik path file/folder di atas.</div>
            </div>

            <div class="border-t border-[#1e2638] pt-2">
              <div class="text-[10px] uppercase tracking-wider text-slate-400 px-2 mb-1">Snapshot Vault ({{ sessionSnapshots.length }})</div>
              <div
                v-for="sn in sessionSnapshots"
                :key="sn.id"
                class="px-2 py-1.5 rounded-lg border border-[#1d2538] bg-[#121724] mb-1.5 space-y-1"
              >
                <div class="flex items-center justify-between gap-1">
                  <span class="text-[11px] font-semibold text-slate-100 truncate">{{ sn.label }}</span>
                  <span class="text-[9px] font-mono px-1 rounded bg-[#1e2638] text-teal-300 shrink-0">{{ sn.environment }}</span>
                </div>
                <div class="text-[10px] font-mono text-slate-500 truncate">{{ sn.remote_path }} · {{ sn.key_count }} key</div>
                <div class="flex gap-1">
                  <button @click="compareWithSnapshot(sn)" class="px-1.5 py-0.5 rounded bg-[#1a2234] hover:bg-[#232f48] text-[10px] text-cyan-300 cursor-pointer">Diff</button>
                  <button @click="restoreSnapshotToEditor(sn)" class="px-1.5 py-0.5 rounded bg-[#1a2234] hover:bg-[#232f48] text-[10px] text-amber-300 cursor-pointer">Muat</button>
                  <button @click="deleteSnapshot(sn.id)" class="px-1.5 py-0.5 rounded bg-rose-950/50 text-[10px] text-rose-300 cursor-pointer">Hapus</button>
                </div>
              </div>
            </div>
          </div>
        </aside>

        <!-- Right Workspace -->
        <section class="flex-1 flex flex-col min-h-0 overflow-hidden bg-[#0b0e15]">
          <div class="px-4 border-b border-[#202738] bg-[#10141f] flex flex-wrap items-center justify-between gap-2 pt-1 shrink-0 text-xs">
            <div class="flex gap-1">
              <button @click="activeTab = 'diff'" :class="['px-3 py-2 rounded-t-lg border border-b-0 cursor-pointer', activeTab === 'diff' ? 'bg-[#0b0e15] text-teal-200 border-[#202738]' : 'text-slate-400 border-transparent']">Diff</button>
              <button @click="activeTab = 'lint'" :class="['px-3 py-2 rounded-t-lg border border-b-0 cursor-pointer', activeTab === 'lint' ? 'bg-[#0b0e15] text-teal-200 border-[#202738]' : 'text-slate-400 border-transparent']">Linter ({{ lintIssues.length }})</button>
              <button @click="activeTab = 'edit'" :class="['px-3 py-2 rounded-t-lg border border-b-0 cursor-pointer', activeTab === 'edit' ? 'bg-[#0b0e15] text-teal-200 border-[#202738]' : 'text-slate-400 border-transparent']">Edit &amp; Push</button>
            </div>
            <div v-if="activePath" class="text-[11px] font-mono text-slate-400 truncate">
              {{ activePath }} (mode {{ remoteMode }})
            </div>
          </div>

          <div v-if="envTruncated" class="px-4 py-2 bg-rose-950/60 border-b border-rose-700/60 text-xs text-rose-200 shrink-0">
            File .env melebihi batas 128 KB sehingga dipotong/tidak dimuat penuh. Tombol Push dinonaktifkan demi keamanan data.
          </div>

          <!-- Diff Tab -->
          <div v-if="activeTab === 'diff'" class="flex-1 overflow-y-auto p-4 space-y-3 text-xs">
            <div v-if="!activePath" class="border border-dashed border-[#26324b] bg-[#0f1420] rounded-xl p-6 max-w-2xl mx-auto my-6 space-y-4">
              <div class="flex items-start gap-3">
                <div class="w-9 h-9 rounded-lg bg-teal-950/70 border border-teal-700/50 text-teal-300 flex items-center justify-center shrink-0">
                  <Icon icon="lucide:file-search" class="w-5 h-5" />
                </div>
                <div class="space-y-1">
                  <h3 class="text-sm font-bold text-slate-100">Belum Ada File .env yang Dimuat</h3>
                  <p class="text-[11px] text-slate-400 leading-relaxed">
                    Fitur ini dipakai untuk membandingkan perbedaan konfigurasi <code class="font-mono text-slate-200">.env</code>, mengaudit kesalahan umum lewat linter, menyimpan snapshot terenkripsi di Vault, dan mengedit file secara aman.
                  </p>
                </div>
              </div>
              <ol class="list-decimal pl-5 space-y-1.5 text-[11px] text-slate-300 leading-relaxed">
                <li>Pilih file dari daftar hasil <strong>Scan</strong> di panel kiri, atau ketik path lengkap (contoh: <code class="font-mono text-teal-300">/var/www/app/.env</code>) lalu klik <strong>Baca</strong>.</li>
                <li>Jika file berada di luar <code class="font-mono text-slate-200">/var/www, /srv, /opt, /app, /root, /home</code>, ketik folder proyeknya di kotak kiri atas lalu klik <strong>Scan</strong>.</li>
                <li>Setelah terbuka, tab <strong>Diff</strong> membandingkan isi server dengan <code class="font-mono text-slate-200">.env.example</code> atau Snapshot Vault, sedangkan tab <strong>Linter</strong> &amp; <strong>Edit &amp; Push</strong> siap dipakai.</li>
              </ol>
            </div>

            <template v-else>
              <div class="flex flex-wrap items-center gap-2">
                <select v-model="compareSource" class="bg-[#151a27] border border-[#2a334a] rounded-lg px-2 py-1 text-slate-200">
                  <option value="example">Bandingkan vs .env.example (Server)</option>
                  <option v-for="sn in sessionSnapshots" :key="'cmp_' + sn.id" :value="`snap:${sn.id}`">
                    Snapshot: {{ sn.label }}
                  </option>
                </select>
                <label class="inline-flex items-center gap-1.5 text-slate-300 cursor-pointer">
                  <input type="checkbox" v-model="diffChangedOnly" class="rounded" />
                  <span>Hanya berbeda</span>
                </label>
              </div>

              <div v-if="compareSource === 'example' && !exampleContent" class="px-3 py-2 rounded-lg bg-[#12192a] border border-cyan-800/40 text-[11px] text-cyan-200">
                File <code class="font-mono">.env.example</code> tidak ditemukan di folder yang sama dengan <code class="font-mono">{{ activePath }}</code>. Semua key di server ditampilkan sebagai <strong>added</strong>; Anda dapat menyimpan Snapshot Vault di tab <strong>Edit &amp; Push</strong> untuk pembanding berikutnya.
              </div>

              <div class="overflow-x-auto border border-[#1e2638] rounded-xl">
                <table class="w-full text-left font-mono text-[11px]">
                  <thead class="bg-[#121725] text-[10px] uppercase text-slate-400 border-b border-[#20293e]">
                    <tr>
                      <th class="px-3 py-2">Status</th>
                      <th class="px-3 py-2">Key</th>
                      <th class="px-3 py-2">Pembanding</th>
                      <th class="px-3 py-2">Server Live</th>
                    </tr>
                  </thead>
                  <tbody class="divide-y divide-[#181f30]">
                    <tr v-for="row in visibleDiffRows" :key="row.key" :class="diffRowBg(row.kind)">
                      <td class="px-3 py-1.5 uppercase text-[10px]">{{ row.kind }}</td>
                      <td class="px-3 py-1.5 text-slate-100">{{ row.key }}</td>
                      <td class="px-3 py-1.5 text-slate-400">{{ formatDiffValue(row.leftValue, row.isSensitive) }}</td>
                      <td class="px-3 py-1.5 text-slate-200">{{ formatDiffValue(row.rightValue, row.isSensitive) }}</td>
                    </tr>
                    <tr v-if="visibleDiffRows.length === 0">
                      <td colspan="4" class="px-3 py-8 text-center text-slate-500 font-sans">Tidak ada perbedaan yang cocok dengan filter.</td>
                    </tr>
                  </tbody>
                </table>
              </div>
            </template>
          </div>

          <!-- Linter Tab -->
          <div v-else-if="activeTab === 'lint'" class="flex-1 overflow-y-auto p-4 space-y-3 text-xs">
            <div class="flex flex-wrap items-center justify-between gap-2">
              <span class="text-slate-300">Ditemukan <strong>{{ lintIssues.length }}</strong> catatan audit statis (mode {{ environment }}).</span>
              <div class="flex gap-2">
                <button v-if="missingKeysFromExample.length" @click="copyMissingKeys" class="px-2.5 py-1 rounded bg-[#182135] hover:bg-[#22304c] text-cyan-300 text-[11px] cursor-pointer">
                  Salin {{ missingKeysFromExample.length }} Key Kurang
                </button>
                <button v-if="lintIssues.length" @click="askAiAboutLint" class="px-2.5 py-1 rounded bg-purple-950/60 border border-purple-700/50 text-purple-200 text-[11px] cursor-pointer">
                  Saran AI (Tanpa Value!)
                </button>
              </div>
            </div>
            <div v-if="lintIssues.length === 0" class="text-center text-emerald-300 py-12 border border-emerald-800/30 bg-emerald-950/15 rounded-xl">
              Konfigurasi bersih — tidak ditemukan peringatan.
            </div>
            <div v-else class="space-y-2">
              <div
                v-for="(issue, i) in lintIssues"
                :key="i"
                class="rounded-lg border px-3 py-2 text-xs"
                :class="issue.severity === 'error' ? 'bg-rose-950/35 border-rose-700/60 text-rose-200' : (issue.severity === 'warn' ? 'bg-amber-950/25 border-amber-700/50 text-amber-200' : 'bg-[#111726] border-[#222c44] text-slate-300')"
              >
                <span class="font-mono text-[10px] uppercase mr-2 font-bold">[{{ issue.code }}]</span>
                <span>{{ issue.message }}</span>
              </div>
            </div>
          </div>

          <!-- Edit & Push Tab -->
          <div v-else class="flex-1 flex flex-col p-4 gap-3 min-h-0 text-xs">
            <div v-if="!valuesRevealed" class="bg-amber-950/30 border border-amber-700/50 rounded-xl p-6 text-center space-y-2">
              <Icon icon="lucide:lock" class="w-8 h-8 text-amber-300 mx-auto" />
              <div class="font-semibold text-amber-200">Editor Terkunci (Safe Mode)</div>
              <p class="text-[11px] text-slate-400">Verifikasi Master Password Vault untuk melihat dan mengedit nilai asli file <code class="font-mono text-slate-200">.env</code>.</p>
              <button @click="handleToggleReveal" class="px-3.5 py-1.5 rounded-lg bg-amber-600 hover:bg-amber-500 text-white font-semibold cursor-pointer">Verifikasi &amp; Buka Editor</button>
            </div>
            <template v-else>
              <div class="flex flex-wrap items-center justify-between gap-2">
                <div class="flex items-center gap-2">
                  <label class="inline-flex items-center gap-1.5 cursor-pointer text-slate-300">
                    <input type="checkbox" v-model="createBackupOnPush" class="rounded" />
                    <span>Backup .boba.bak (0600)</span>
                  </label>
                  <input v-model="restartHint" placeholder="Restart opsional (pm2:api / systemd:app)" class="w-60 bg-[#151a27] border border-[#2a334a] rounded px-2 py-1 text-[11px] font-mono" />
                </div>
                <div class="flex items-center gap-2">
                  <button @click="saveSnapshotToVault" :disabled="!activePath || envTruncated" class="px-3 py-1.5 rounded-lg bg-teal-950/70 hover:bg-teal-900/80 border border-teal-700/60 text-teal-200 disabled:opacity-40 cursor-pointer">
                    Simpan Snapshot Vault
                  </button>
                  <button @click="pushToServer" :disabled="!activePath || envTruncated || isPushing" class="px-3.5 py-1.5 rounded-lg bg-emerald-600 hover:bg-emerald-500 disabled:opacity-40 text-white font-semibold cursor-pointer">
                    {{ isPushing ? 'Mendorong...' : 'Push ke Server' }}
                  </button>
                </div>
              </div>
              <textarea
                v-model="editorContent"
                class="flex-1 min-h-[240px] w-full bg-[#070a10] border border-[#242e45] focus:border-teal-500 rounded-xl p-3 font-mono text-xs text-slate-100 focus:outline-none select-text resize-none"
              ></textarea>
            </template>
          </div>
        </section>
      </div>
    </div>

    <!-- Master Password Verification Sub-Modal -->
    <Teleport to="body">
      <div v-if="isVerifyModalOpen" class="fixed inset-0 z-[75] flex items-center justify-center bg-black/75 backdrop-blur-sm p-4" @click.self="closeVerify">
        <div class="bg-[#141824] border border-teal-700/60 rounded-xl max-w-sm w-full p-5 space-y-3 text-slate-200 shadow-2xl">
          <h3 class="text-sm font-bold text-teal-300">Verifikasi Master Password Vault</h3>
          <p class="text-xs text-slate-400">Masukkan Master Password / PIN Vault untuk membuka nilai rahasia <code class="font-mono text-slate-200">.env</code> sementara.</p>
          <input
            v-model="verifyInput"
            type="password"
            autocomplete="current-password"
            placeholder="Master Password / PIN Vault..."
            @keyup.enter="submitVerify"
            class="w-full bg-[#0a0d14] border border-[#2a334a] focus:border-teal-500 rounded-lg px-3 py-2 text-xs font-mono text-slate-100 focus:outline-none"
          />
          <p v-if="verifyError" class="text-[11px] text-rose-300">{{ verifyError }}</p>
          <div class="flex justify-end gap-2 pt-1">
            <button @click="closeVerify" class="px-3 py-1.5 rounded bg-[#1e2436] text-xs cursor-pointer">Batal</button>
            <button @click="submitVerify" class="px-3 py-1.5 rounded bg-teal-600 hover:bg-teal-500 text-white text-xs font-semibold cursor-pointer">Verifikasi</button>
          </div>
        </div>
      </div>
    </Teleport>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, watch, onMounted, onUnmounted } from 'vue';
import { Icon } from '@iconify/vue';
import { useVaultStore } from '../stores/vaultStore.js';
import { useDialogStore } from '../stores/dialogStore.js';
import { useAiAgentStore } from '../stores/aiAgentStore.js';
import { tauriBridge } from '../services/tauriBridge.js';
import EnvGuidePanel from './EnvGuidePanel.vue';
import {
  parseEnvFile,
  computeEnvDiff,
  lintEnvFile,
  maskEnvValue,
  buildSafeAiEnvLintPrompt,
  buildDetectEnvFilesCommand,
  buildReadEnvPairCommand,
  parseReadEnvPairOutput,
  buildWriteEnvAtomicCommand,
  DEFAULT_ENV_SCAN_ROOTS,
  sha256Hex,
  type EnvStage,
  type EnvSnapshotItem,
  type EnvDiffKind,
} from '../utils/envConfigDiff.js';

const props = defineProps<{
  isOpen: boolean;
  sessionId: string;
  vaultSessionId?: string;
  hostTitle: string;
  initialPath?: string;
  initialUseSudo?: boolean;
}>();

const emit = defineEmits(['close']);
const vaultStore = useVaultStore();
const dialogStore = useDialogStore();
const aiStore = useAiAgentStore();

const isGuideOpen = ref(false);
const useSudo = ref(Boolean(props.initialUseSudo));
const sudoPass = ref('');
const isLoading = ref(false);
const isDetecting = ref(false);
const isPushing = ref(false);

const remotePathInput = ref(props.initialPath || '/var/www');
const activePath = ref('');
const remoteMode = ref('600');
const environment = ref<EnvStage>('production');
const detectedPaths = ref<string[]>([]);
const hasScanned = ref(false);
const scanError = ref('');
const lastScanRoots = ref<string[]>([...DEFAULT_ENV_SCAN_ROOTS]);
const activeTab = ref<'diff' | 'lint' | 'edit'>('diff');

const lastScanSummary = computed(() => lastScanRoots.value.join(', '));

const remoteContent = ref('');
const exampleContent = ref('');
const editorContent = ref('');
const envTruncated = ref(false);
const compareSource = ref('example');
const diffChangedOnly = ref(false);
const createBackupOnPush = ref(true);
const restartHint = ref('');

const valuesRevealed = ref(false);
const isVerifyModalOpen = ref(false);
const verifyInput = ref('');
const verifyError = ref('');

let loadSeq = 0;

const ownerId = computed(() => props.vaultSessionId || props.sessionId);
const sessionSnapshots = computed<EnvSnapshotItem[]>(() =>
  ((vaultStore.vault.env_snapshots || []) as EnvSnapshotItem[]).filter((s) => s.session_id === ownerId.value),
);

const compareLeftText = computed(() => {
  if (compareSource.value.startsWith('snap:')) {
    const id = compareSource.value.slice(5);
    return sessionSnapshots.value.find((s) => s.id === id)?.content || '';
  }
  return exampleContent.value;
});

const diffRows = computed(() => computeEnvDiff(compareLeftText.value, remoteContent.value));
const visibleDiffRows = computed(() =>
  diffChangedOnly.value ? diffRows.value.filter((r) => r.kind !== 'unchanged') : diffRows.value,
);

const lintIssues = computed(() =>
  remoteContent.value || activePath.value
    ? lintEnvFile(remoteContent.value, {
        environment: environment.value,
        exampleContent: exampleContent.value || undefined,
        remotePath: activePath.value || undefined,
      })
    : [],
);

const missingKeysFromExample = computed(() =>
  lintIssues.value.filter((i) => i.code === 'MISSING_FROM_EXAMPLE' && i.key).map((i) => i.key!),
);

function diffRowBg(kind: EnvDiffKind): string {
  if (kind === 'added') return 'bg-emerald-950/20';
  if (kind === 'removed') return 'bg-rose-950/20';
  if (kind === 'changed') return 'bg-amber-950/20';
  return '';
}

function formatDiffValue(val: string | undefined, sensitive: boolean): string {
  if (val === undefined) return '—';
  if (!valuesRevealed.value && sensitive) return maskEnvValue(val);
  return val || '(kosong)';
}

function clearPlaintextState() {
  valuesRevealed.value = false;
  remoteContent.value = '';
  exampleContent.value = '';
  editorContent.value = '';
  sudoPass.value = '';
  verifyInput.value = '';
  verifyError.value = '';
}

function handleToggleReveal() {
  if (valuesRevealed.value) {
    valuesRevealed.value = false;
    return;
  }
  verifyInput.value = '';
  verifyError.value = '';
  isVerifyModalOpen.value = true;
}

function closeVerify() {
  isVerifyModalOpen.value = false;
  verifyInput.value = '';
  verifyError.value = '';
}

function submitVerify() {
  verifyError.value = '';
  if (!vaultStore.isUnlocked) {
    verifyError.value = 'Vault sedang terkunci.';
    return;
  }
  if (!vaultStore.verifyMasterPassword(verifyInput.value)) {
    verifyError.value = 'Master Password / PIN Vault salah.';
    return;
  }
  valuesRevealed.value = true;
  closeVerify();
}

async function execSudo(cmd: string) {
  return await tauriBridge.sshExecSudoCommand(
    props.sessionId,
    cmd,
    useSudo.value,
    sudoPass.value || undefined,
  );
}

async function detectEnvFiles(customRoot?: string) {
  isDetecting.value = true;
  scanError.value = '';
  const candidate = (customRoot ?? remotePathInput.value).trim();
  const extraRoots: string[] = [];
  if (candidate.startsWith('/')) {
    extraRoots.push(candidate);
    const baseName = candidate.split('/').pop() || '';
    if (baseName.startsWith('.env')) {
      const parent = candidate.slice(0, candidate.lastIndexOf('/')) || '/';
      extraRoots.push(parent);
    }
  }
  const uniqueRoots = Array.from(new Set([...DEFAULT_ENV_SCAN_ROOTS, ...extraRoots]));
  lastScanRoots.value = uniqueRoots;
  try {
    const out = await execSudo(buildDetectEnvFilesCommand(extraRoots, useSudo.value && !sudoPass.value));
    detectedPaths.value = out.split('\n').map((s) => s.trim()).filter(Boolean);
    hasScanned.value = true;
    if (detectedPaths.value.length > 0 && !activePath.value) {
      remotePathInput.value = detectedPaths.value[0]!;
    }
  } catch (err: any) {
    scanError.value = String(err);
    hasScanned.value = true;
    dialogStore.showToast(`Gagal memindai file .env: ${err}`, 'error');
  } finally {
    isDetecting.value = false;
  }
}

const isEditorDirty = computed(
  () => valuesRevealed.value && editorContent.value !== remoteContent.value,
);

async function confirmDiscardIfDirty(): Promise<boolean> {
  if (!isEditorDirty.value) return true;
  return await dialogStore.confirm({
    title: 'Perubahan .env Belum Di-push',
    description: 'Ada perubahan lokal di editor yang belum disimpan/push ke server. Tetap buang perubahan?',
    confirmText: 'Buang Perubahan',
    isDestructive: true,
  });
}

async function loadRemoteEnv(path: string) {
  const clean = path.trim();
  if (!clean) return;
  if (!(await confirmDiscardIfDirty())) return;
  const seq = ++loadSeq;
  isLoading.value = true;
  try {
    const cmd = buildReadEnvPairCommand(clean, { useSudo: useSudo.value && !sudoPass.value });
    const out = await execSudo(cmd);
    if (seq !== loadSeq) return;
    if (out.includes('BASE64_MISSING')) {
      throw new Error('Utilitas base64 tidak tersedia di server.');
    }
    const parsed = parseReadEnvPairOutput(out);
    if (parsed.isDir) {
      dialogStore.showToast(`"${clean}" adalah folder — memindai file .env di dalamnya...`, 'info');
      void detectEnvFiles(clean);
      return;
    }
    activePath.value = clean;
    remotePathInput.value = clean;
    remoteMode.value = parsed.mode;
    envTruncated.value = parsed.truncated;
    remoteContent.value = parsed.content;
    exampleContent.value = parsed.exampleContent;
    editorContent.value = parsed.content;
    if (!parsed.exists) {
      dialogStore.showToast(`File ${clean} belum ada (Anda dapat membuatnya via Push).`, 'info');
    }
  } catch (err: any) {
    if (seq !== loadSeq) return;
    dialogStore.showToast(`Gagal membaca ${clean}: ${err}`, 'error');
  } finally {
    if (seq === loadSeq) isLoading.value = false;
  }
}

function compareWithSnapshot(sn: EnvSnapshotItem) {
  compareSource.value = `snap:${sn.id}`;
  activeTab.value = 'diff';
}

async function restoreSnapshotToEditor(sn: EnvSnapshotItem) {
  if (!(await confirmDiscardIfDirty())) return;
  activePath.value = sn.remote_path;
  remotePathInput.value = sn.remote_path;
  environment.value = sn.environment;
  editorContent.value = sn.content;
  activeTab.value = 'edit';
  if (!valuesRevealed.value) {
    handleToggleReveal();
  }
}

async function saveSnapshotToVault() {
  if (!activePath.value || envTruncated.value) return;
  const parsed = parseEnvFile(editorContent.value);
  const hash = await sha256Hex(editorContent.value);
  const label = `${activePath.value.split('/').slice(-2).join('/')} (${environment.value})`;
  const snap: EnvSnapshotItem = {
    id: `env_${Date.now().toString(36)}`,
    session_id: ownerId.value,
    label,
    remote_path: activePath.value,
    environment: environment.value,
    content: editorContent.value,
    key_count: parsed.entries.length,
    sha256: hash,
    created_at: new Date().toISOString(),
    restart_hint: restartHint.value.trim() || undefined,
  };
  await vaultStore.saveEnvSnapshot(snap);
  dialogStore.showToast(`Snapshot "${label}" tersimpan terenkripsi di Vault.`, 'success');
}

async function deleteSnapshot(id: string) {
  const ok = await dialogStore.confirm({
    title: 'Hapus Snapshot Vault?',
    description: 'Snapshot ini akan dihapus permanen dari Vault E2EE.',
    confirmText: 'Hapus',
    isDestructive: true,
  });
  if (!ok) return;
  await vaultStore.removeEnvSnapshot(id);
  if (compareSource.value === `snap:${id}`) {
    compareSource.value = 'example';
  }
}

async function pushToServer() {
  if (!activePath.value || envTruncated.value || isPushing.value) return;
  const wipingToEmpty = remoteContent.value.trim().length > 0 && editorContent.value.trim().length === 0;
  const removedKeys = computeEnvDiff(remoteContent.value, editorContent.value)
    .filter((r) => r.kind === 'removed')
    .map((r) => r.key);
  const desc = wipingToEmpty
    ? `Bahaya! Anda akan menimpa ${activePath.value} menjadi kosong. Pastikan ini disengaja sebelum melanjutkan.`
    : removedKeys.length > 5
      ? `Peringatan: ${removedKeys.length} key akan dihapus (${removedKeys.slice(0, 8).join(', ')}...). Lanjutkan push ke ${activePath.value}?`
      : `Tulis perubahan secara atomik ke ${activePath.value} (backup 0600 & pertahankan permission)?`;
  const ok = await dialogStore.confirm({
    title: wipingToEmpty ? 'Timpa .env Menjadi Kosong?' : 'Push File .env ke Server',
    description: desc,
    confirmText: wipingToEmpty ? 'Ya, Kosongkan' : 'Push Sekarang',
    isDestructive: wipingToEmpty || removedKeys.length > 5,
  });
  if (!ok) return;

  isPushing.value = true;
  try {
    const cmd = buildWriteEnvAtomicCommand(activePath.value, editorContent.value, {
      useSudo: useSudo.value && !sudoPass.value,
      createBackup: createBackupOnPush.value,
      restartHint: restartHint.value.trim() || undefined,
    });
    const out = await execSudo(cmd);
    remoteContent.value = editorContent.value;
    if (out.includes('RESTART_FAILED')) {
      dialogStore.showToast('File .env tersimpan, tetapi restart service gagal!', 'warning');
    } else {
      dialogStore.showToast(`File ${activePath.value} berhasil diperbarui.`, 'success');
    }
  } catch (err: any) {
    dialogStore.showToast(`Gagal push .env: ${err}`, 'error');
  } finally {
    isPushing.value = false;
  }
}

async function copyMissingKeys() {
  try {
    await navigator.clipboard.writeText(missingKeysFromExample.value.map((k) => `${k}=`).join('\n'));
    dialogStore.showToast('Nama key yang kurang disalin (tanpa nilai).', 'success');
  } catch {
    dialogStore.showToast('Gagal menyalin.', 'error');
  }
}

async function askAiAboutLint() {
  const prompt = buildSafeAiEnvLintPrompt(activePath.value || '.env', lintIssues.value);
  aiStore.openDrawer(props.sessionId);
  await aiStore.sendMessage(prompt);
}

async function handleClose() {
  if (!(await confirmDiscardIfDirty())) return;
  clearPlaintextState();
  emit('close');
}

function handleKeydown(e: KeyboardEvent) {
  if (!props.isOpen || dialogStore.isOpen) return;
  if (e.key === 'Escape') {
    e.stopPropagation();
    if (isVerifyModalOpen.value) {
      closeVerify();
      return;
    }
    handleClose();
  }
}

watch(
  () => vaultStore.isUnlocked,
  (unlocked) => {
    if (!unlocked) clearPlaintextState();
  },
);

watch(
  () => props.isOpen,
  (val) => {
    if (val) {
      useSudo.value = Boolean(props.initialUseSudo);
      valuesRevealed.value = false;
      if (props.initialPath) {
        remotePathInput.value = props.initialPath;
        void loadRemoteEnv(props.initialPath);
      } else {
        void detectEnvFiles();
      }
    } else {
      clearPlaintextState();
    }
  },
  { immediate: true },
);

onMounted(() => window.addEventListener('keydown', handleKeydown));
onUnmounted(() => {
  clearPlaintextState();
  window.removeEventListener('keydown', handleKeydown);
});
</script>
