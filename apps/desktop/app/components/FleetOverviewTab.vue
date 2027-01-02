<template>
  <div class="h-full w-full flex flex-col bg-[#090c14] text-slate-200 overflow-hidden select-none">
    <!-- Top Header Bar -->
    <header class="bg-[#0f131e] border-b border-[#1f2638] px-4 py-3 flex flex-wrap items-center justify-between gap-3 shrink-0">
      <div class="flex items-center gap-3 min-w-0">
        <div class="w-9 h-9 rounded-lg bg-cyan-950/60 border border-cyan-600/40 text-cyan-300 flex items-center justify-center shrink-0">
          <Icon icon="lucide:layout-grid" class="w-5 h-5" />
        </div>
        <div class="min-w-0">
          <h1 class="text-sm font-bold text-slate-100 leading-tight">Fleet Overview &amp; Multi-Server</h1>
          <p class="text-[11px] text-slate-400 truncate mt-0.5">
            Ringkasan status semua server Vault (on-demand scan, pakai ulang tab aktif, dukung ProxyJump).
          </p>
        </div>
      </div>

      <div class="flex flex-wrap items-center gap-2">
        <select
          v-model.number="autoScanSec"
          class="h-8 bg-[#151a27] border border-[#2a3349] rounded-lg px-2 text-xs font-mono text-slate-300 focus:outline-none focus:border-cyan-500"
          title="Interval scan otomatis (berhenti saat aplikasi disembunyikan)"
        >
          <option :value="0">Auto: Off</option>
          <option :value="30">Auto: 30d</option>
          <option :value="60">Auto: 60d</option>
        </select>

        <button
          @click="isGuideOpen = !isGuideOpen"
          :class="[
            'h-8 px-2.5 border rounded-lg text-xs font-medium inline-flex items-center gap-1.5 transition cursor-pointer',
            isGuideOpen
              ? 'bg-cyan-600/20 border-cyan-500/60 text-cyan-200'
              : 'bg-[#1a2234] hover:bg-[#24304a] border-[#2f3c5c] text-slate-300'
          ]"
        >
          <Icon icon="lucide:book-open" class="w-3.5 h-3.5" />
          <span class="hidden sm:inline">Panduan</span>
        </button>

        <button
          @click="isBroadcastOpen = true"
          class="h-8 px-3 rounded-lg bg-[#1a2234] hover:bg-[#24304a] border border-[#2f3c5c] text-cyan-300 text-xs font-medium inline-flex items-center gap-1.5 transition cursor-pointer"
        >
          <Icon icon="lucide:terminal-square" class="w-3.5 h-3.5" />
          <span>Broadcast ({{ selectedForBroadcast.size }})</span>
        </button>

        <button
          @click="isAlertModalOpen = true"
          class="h-8 px-2.5 rounded-lg bg-[#1a2234] hover:bg-[#24304a] border border-[#2f3c5c] text-amber-300 text-xs font-medium inline-flex items-center gap-1.5 transition cursor-pointer"
          title="Pengaturan Alert & Webhook"
        >
          <Icon icon="lucide:bell-ring" class="w-3.5 h-3.5" />
          <span class="hidden sm:inline">Alert</span>
        </button>

        <button
          @click="exportCsv"
          :disabled="snapshots.length === 0"
          class="h-8 px-2.5 rounded-lg bg-[#1a2234] hover:bg-[#24304a] border border-[#2f3c5c] text-slate-300 disabled:opacity-40 text-xs font-medium inline-flex items-center gap-1.5 transition cursor-pointer"
          title="Ekspor ringkasan fleet ke CSV"
        >
          <Icon icon="lucide:download" class="w-3.5 h-3.5" />
        </button>

        <button
          v-if="isScanning"
          @click="stopScan"
          class="h-8 px-3 rounded-lg bg-rose-900/70 hover:bg-rose-800 border border-rose-700 text-rose-100 text-xs font-semibold inline-flex items-center gap-1.5 cursor-pointer"
        >
          <Icon icon="lucide:square" class="w-3.5 h-3.5" />
          <span>Stop Scan</span>
        </button>
        <button
          v-else
          @click="scanAll"
          :disabled="vaultStore.vault.sessions.length === 0"
          class="h-8 px-3 rounded-lg bg-cyan-600 hover:bg-cyan-500 disabled:opacity-40 text-white text-xs font-semibold inline-flex items-center gap-1.5 transition cursor-pointer"
        >
          <Icon icon="lucide:radar" class="w-3.5 h-3.5" />
          <span>Pindai Semua</span>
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
          Klik <strong>Pindai Semua</strong> untuk mengecek status online, CPU, RAM, Disk, Load, dan masa berlaku SSL seluruh server Vault sekaligus (memakai ulang tab SSH aktif agar tidak membuka koneksi dobel).
        </p>
      </div>
      <div class="bg-[#12192b] border border-[#22304c] rounded-lg p-2.5 space-y-1">
        <div class="font-semibold text-cyan-300">2. Filter &amp; Tampilan</div>
        <p class="text-slate-400 leading-relaxed">
          Gunakan kolom pencarian, filter folder, chip status (<strong>Online</strong>, <strong>Offline</strong>, <strong>Perlu Perhatian</strong>), serta tombol Grid/Tabel. Aktifkan <strong>Auto: 30d/60d</strong> bila ingin scan berkala otomatis.
        </p>
      </div>
      <div class="bg-[#12192b] border border-[#22304c] rounded-lg p-2.5 space-y-1">
        <div class="font-semibold text-emerald-300">3. Broadcast Command</div>
        <p class="text-slate-400 leading-relaxed">
          Centang kotak pada kartu atau baris server yang ingin dituju, lalu klik <strong>Broadcast (N)</strong> untuk menjalankan satu perintah non-interaktif ke banyak server secara paralel.
        </p>
      </div>
      <div class="bg-[#12192b] border border-[#22304c] rounded-lg p-2.5 space-y-1">
        <div class="font-semibold text-amber-300">4. ProxyJump &amp; Alert</div>
        <p class="text-slate-400 leading-relaxed">
          Server berlabel <code class="font-mono text-cyan-300">JUMP</code> otomatis terhubung lewat bastion yang dipilih di form Edit Sesi SSH. Klik <strong>Alert</strong> untuk mengatur notifikasi Telegram, Discord, atau Slack.
        </p>
      </div>
    </div>

    <!-- Summary KPI Strip -->
    <div class="px-4 py-3 border-b border-[#1c2233] bg-[#0c1018] grid grid-cols-2 md:grid-cols-5 gap-2.5 shrink-0">
      <div class="bg-[#121726] border border-[#202940] rounded-lg px-3 py-2">
        <div class="text-[10px] uppercase tracking-wider text-slate-400">Total Server</div>
        <div class="text-lg font-bold font-mono text-slate-100">{{ summary.total }}</div>
      </div>
      <div class="bg-[#121726] border border-emerald-800/40 rounded-lg px-3 py-2">
        <div class="text-[10px] uppercase tracking-wider text-emerald-400">Online</div>
        <div class="text-lg font-bold font-mono text-emerald-300">{{ summary.online }}</div>
      </div>
      <div class="bg-[#121726] border border-rose-800/40 rounded-lg px-3 py-2">
        <div class="text-[10px] uppercase tracking-wider text-rose-400">Offline / Auth Error</div>
        <div class="text-lg font-bold font-mono text-rose-300">{{ summary.offline }}</div>
      </div>
      <div class="bg-[#121726] border border-amber-800/40 rounded-lg px-3 py-2">
        <div class="text-[10px] uppercase tracking-wider text-amber-400">Perlu Perhatian</div>
        <div class="text-lg font-bold font-mono text-amber-300">{{ summary.attention }}</div>
      </div>
      <div class="bg-[#121726] border border-cyan-800/40 rounded-lg px-3 py-2">
        <div class="text-[10px] uppercase tracking-wider text-cyan-400">SSL &lt; 14 Hari</div>
        <div class="text-lg font-bold font-mono text-cyan-300">{{ summary.sslExpiring }}</div>
      </div>
    </div>

    <!-- Filter Toolbar -->
    <div class="px-4 py-2.5 border-b border-[#1c2233] bg-[#0d111b] flex flex-wrap items-center justify-between gap-2 shrink-0 text-xs">
      <div class="flex flex-wrap items-center gap-2">
        <input
          v-model="searchQuery"
          type="text"
          placeholder="Cari nama / host..."
          class="bg-[#151a27] border border-[#2a3349] rounded-lg px-2.5 py-1 text-xs text-slate-100 focus:outline-none focus:border-cyan-500 w-48"
        />
        <select
          v-model="folderFilter"
          class="bg-[#151a27] border border-[#2a3349] rounded-lg px-2 py-1 text-xs text-slate-300 focus:outline-none focus:border-cyan-500"
        >
          <option value="__all__">Semua Folder</option>
          <option value="__none__">Tanpa Folder</option>
          <option v-for="f in sessionFolders" :key="f.id" :value="f.id">{{ f.name }}</option>
        </select>
        <div class="flex items-center gap-1">
          <button
            v-for="chip in statusChips"
            :key="chip.value"
            @click="statusFilter = chip.value"
            :class="[
              'px-2.5 py-1 rounded-full text-[11px] border transition cursor-pointer',
              statusFilter === chip.value
                ? 'bg-cyan-950/70 border-cyan-500/60 text-cyan-200'
                : 'bg-[#141a28] border-[#252e44] text-slate-400 hover:text-slate-200'
            ]"
          >{{ chip.label }}</button>
        </div>
      </div>

      <div class="flex items-center gap-1 bg-[#141926] border border-[#252e44] rounded-lg p-0.5">
        <button
          @click="viewMode = 'grid'"
          :class="['px-2 py-1 rounded text-[11px] cursor-pointer', viewMode === 'grid' ? 'bg-cyan-600/30 text-cyan-200' : 'text-slate-400 hover:text-slate-200']"
        >
          <Icon icon="lucide:grid-2x2" class="w-3.5 h-3.5" />
        </button>
        <button
          @click="viewMode = 'table'"
          :class="['px-2 py-1 rounded text-[11px] cursor-pointer', viewMode === 'table' ? 'bg-cyan-600/30 text-cyan-200' : 'text-slate-400 hover:text-slate-200']"
        >
          <Icon icon="lucide:table" class="w-3.5 h-3.5" />
        </button>
      </div>
    </div>

    <!-- Main List Area -->
    <div class="flex-1 overflow-y-auto p-4">
      <div v-if="filteredSnapshots.length === 0" class="h-full flex flex-col items-center justify-center text-slate-500 text-xs space-y-2 py-16">
        <Icon icon="lucide:server-off" class="w-10 h-10 opacity-40" />
        <span>Tidak ada server untuk ditampilkan. Tambahkan sesi SSH di sidebar atau sesuaikan filter.</span>
      </div>

      <!-- Grid View -->
      <div v-else-if="viewMode === 'grid'" class="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-3 gap-3">
        <div
          v-for="snap in filteredSnapshots"
          :key="snap.sessionId"
          class="bg-[#111622] border rounded-xl p-3.5 space-y-3 transition"
          :class="cardBorderClass(snap)"
        >
          <div class="flex items-start justify-between gap-2">
            <div class="flex items-start gap-2 min-w-0">
              <input
                type="checkbox"
                :checked="selectedForBroadcast.has(snap.sessionId)"
                @change="toggleBroadcastSelect(snap.sessionId)"
                class="mt-1 rounded bg-[#0a0d14] border-[#313e59] text-cyan-500 focus:ring-0 cursor-pointer"
                title="Pilih untuk Broadcast Command"
              />
              <div class="min-w-0">
                <div class="flex items-center gap-1.5 flex-wrap">
                  <span class="text-xs font-bold text-slate-100 truncate">{{ snap.name }}</span>
                  <span v-if="snap.viaJump" class="text-[9px] px-1.5 py-0.2 rounded bg-cyan-950/70 border border-cyan-800/50 text-cyan-300 font-mono">JUMP</span>
                  <span v-if="snap.reusedActive" class="text-[9px] px-1.5 py-0.2 rounded bg-emerald-950/60 border border-emerald-800/50 text-emerald-300 font-mono">TAB</span>
                </div>
                <div class="text-[11px] font-mono text-slate-400 truncate">{{ snap.host }}:{{ snap.port }}</div>
              </div>
            </div>
            <span class="px-2 py-0.5 rounded-full text-[10px] font-semibold shrink-0 inline-flex items-center gap-1" :class="statusBadgeClass(snap.status)">
              <Icon v-if="snap.status === 'checking'" icon="lucide:loader-2" class="w-3 h-3 animate-spin" />
              <span>{{ statusLabel(snap.status) }}</span>
            </span>
          </div>

          <div v-if="snap.status === 'online'" class="space-y-2">
            <div class="grid grid-cols-4 gap-2 text-center">
              <div class="bg-[#0b0f18] rounded-lg py-1.5 px-1 border border-[#1d2538]">
                <div class="text-[9px] text-slate-400">CPU</div>
                <div class="text-xs font-mono font-bold" :class="metricTextClass(snap.cpuPercent, THRESHOLD_RULES.cpu)">{{ Math.round(snap.cpuPercent || 0) }}%</div>
              </div>
              <div class="bg-[#0b0f18] rounded-lg py-1.5 px-1 border border-[#1d2538]">
                <div class="text-[9px] text-slate-400">RAM</div>
                <div class="text-xs font-mono font-bold" :class="metricTextClass(snap.ramPercent, THRESHOLD_RULES.ram)">{{ Math.round(snap.ramPercent || 0) }}%</div>
              </div>
              <div class="bg-[#0b0f18] rounded-lg py-1.5 px-1 border border-[#1d2538]">
                <div class="text-[9px] text-slate-400">DISK</div>
                <div class="text-xs font-mono font-bold" :class="metricTextClass(snap.diskPercent, THRESHOLD_RULES.disk)">{{ Math.round(snap.diskPercent || 0) }}%</div>
              </div>
              <div class="bg-[#0b0f18] rounded-lg py-1.5 px-1 border border-[#1d2538]">
                <div class="text-[9px] text-slate-400">LOAD</div>
                <div class="text-xs font-mono font-bold" :class="metricTextClass(snap.loadRatio, THRESHOLD_RULES.load)">{{ snap.loadRatio ?? 0 }}</div>
              </div>
            </div>
            <div class="flex flex-wrap items-center justify-between gap-2 text-[10px] font-mono text-slate-400">
              <span>{{ snap.latencyMs }} ms · {{ snap.uptime || 'uptime -' }}</span>
              <span
                v-if="snap.nearestSslDays !== null && snap.nearestSslDays !== undefined"
                :class="snap.nearestSslDays < 14 ? 'text-amber-300 font-semibold' : 'text-emerald-300'"
              >
                SSL {{ snap.nearestSslDays }}h
              </span>
            </div>
          </div>

          <div v-else-if="snap.error" class="text-[11px] font-mono text-rose-300 bg-rose-950/30 border border-rose-900/50 rounded-lg px-2.5 py-1.5 break-all">
            {{ snap.error }}
          </div>
          <div v-else class="text-[11px] text-slate-500 italic">
            Klik Pindai Semua atau tombol scan pada kartu untuk mengecek status.
          </div>

          <div class="flex items-center justify-between gap-1.5 pt-1 border-t border-[#1e2638]">
            <div class="flex items-center gap-1">
              <button
                @click="openTerminal(snap.sessionId)"
                class="px-2 py-1 rounded bg-[#182135] hover:bg-[#22304c] text-[10px] text-sky-300 inline-flex items-center gap-1 cursor-pointer"
                title="Buka Terminal SSH"
              >
                <Icon icon="lucide:terminal" class="w-3 h-3" />
                <span>SSH</span>
              </button>
              <button
                @click="openSftp(snap.sessionId)"
                class="px-2 py-1 rounded bg-[#182135] hover:bg-[#22304c] text-[10px] text-cyan-300 inline-flex items-center gap-1 cursor-pointer"
                title="Buka SFTP"
              >
                <Icon icon="lucide:folder-sync" class="w-3 h-3" />
                <span>SFTP</span>
              </button>
              <button
                @click="openMonitoring(snap.sessionId)"
                class="px-2 py-1 rounded bg-[#182135] hover:bg-[#22304c] text-[10px] text-emerald-300 inline-flex items-center gap-1 cursor-pointer"
                title="Buka Monitoring Window"
              >
                <Icon icon="lucide:activity" class="w-3 h-3" />
                <span>Monitor</span>
              </button>
            </div>
            <button
              @click="probeSingle(snap.sessionId)"
              :disabled="snap.status === 'checking'"
              class="p-1.5 rounded bg-[#182135] hover:bg-[#22304c] text-slate-300 disabled:opacity-40 cursor-pointer"
              title="Pindai ulang server ini"
            >
              <Icon icon="lucide:refresh-cw" :class="['w-3 h-3', snap.status === 'checking' ? 'animate-spin' : '']" />
            </button>
          </div>
        </div>
      </div>

      <!-- Table View -->
      <div v-else class="overflow-x-auto border border-[#1f2739] rounded-xl bg-[#0e121b]">
        <table class="w-full text-xs text-left">
          <thead class="bg-[#141926] text-[10px] uppercase text-slate-400 border-b border-[#20293e]">
            <tr>
              <th class="px-3 py-2 w-8"></th>
              <th class="px-3 py-2">Server</th>
              <th class="px-3 py-2">Status</th>
              <th class="px-3 py-2 text-right">Latensi</th>
              <th class="px-3 py-2 text-right">CPU</th>
              <th class="px-3 py-2 text-right">RAM</th>
              <th class="px-3 py-2 text-right">Swap</th>
              <th class="px-3 py-2 text-right">Disk</th>
              <th class="px-3 py-2 text-right">Load</th>
              <th class="px-3 py-2 text-right">SSL</th>
              <th class="px-3 py-2 text-right">Aksi</th>
            </tr>
          </thead>
          <tbody class="divide-y divide-[#1a2132]">
            <tr v-for="snap in filteredSnapshots" :key="snap.sessionId" class="hover:bg-[#141a29]">
              <td class="px-3 py-2">
                <input
                  type="checkbox"
                  :checked="selectedForBroadcast.has(snap.sessionId)"
                  @change="toggleBroadcastSelect(snap.sessionId)"
                  class="rounded bg-[#0a0d14] border-[#313e59] text-cyan-500 cursor-pointer"
                />
              </td>
              <td class="px-3 py-2">
                <div class="font-semibold text-slate-100">{{ snap.name }}</div>
                <div class="text-[10px] font-mono text-slate-400">{{ snap.host }}:{{ snap.port }} {{ snap.viaJump ? '[JUMP]' : '' }}</div>
              </td>
              <td class="px-3 py-2">
                <span class="px-2 py-0.5 rounded-full text-[10px]" :class="statusBadgeClass(snap.status)">{{ statusLabel(snap.status) }}</span>
              </td>
              <td class="px-3 py-2 text-right font-mono">{{ snap.latencyMs !== undefined ? `${snap.latencyMs}ms` : '-' }}</td>
              <td class="px-3 py-2 text-right font-mono" :class="metricTextClass(snap.cpuPercent, THRESHOLD_RULES.cpu)">{{ snap.cpuPercent !== undefined ? `${Math.round(snap.cpuPercent)}%` : '-' }}</td>
              <td class="px-3 py-2 text-right font-mono" :class="metricTextClass(snap.ramPercent, THRESHOLD_RULES.ram)">{{ snap.ramPercent !== undefined ? `${Math.round(snap.ramPercent)}%` : '-' }}</td>
              <td class="px-3 py-2 text-right font-mono" :class="metricTextClass(snap.swapPercent, THRESHOLD_RULES.swap)">{{ snap.swapPercent !== undefined ? `${Math.round(snap.swapPercent)}%` : '-' }}</td>
              <td class="px-3 py-2 text-right font-mono" :class="metricTextClass(snap.diskPercent, THRESHOLD_RULES.disk)">{{ snap.diskPercent !== undefined ? `${Math.round(snap.diskPercent)}%` : '-' }}</td>
              <td class="px-3 py-2 text-right font-mono" :class="metricTextClass(snap.loadRatio, THRESHOLD_RULES.load)">{{ snap.loadRatio ?? '-' }}</td>
              <td class="px-3 py-2 text-right font-mono" :class="snap.nearestSslDays !== null && snap.nearestSslDays !== undefined && snap.nearestSslDays < 14 ? 'text-amber-300' : 'text-slate-400'">
                {{ snap.nearestSslDays !== null && snap.nearestSslDays !== undefined ? `${snap.nearestSslDays}h` : '-' }}
              </td>
              <td class="px-3 py-2 text-right">
                <div class="inline-flex items-center gap-1">
                  <button @click="openTerminal(snap.sessionId)" class="px-1.5 py-0.5 rounded bg-[#182135] hover:bg-[#22304c] text-[10px] text-sky-300 cursor-pointer">SSH</button>
                  <button @click="openSftp(snap.sessionId)" class="px-1.5 py-0.5 rounded bg-[#182135] hover:bg-[#22304c] text-[10px] text-cyan-300 cursor-pointer">SFTP</button>
                  <button @click="probeSingle(snap.sessionId)" class="px-1.5 py-0.5 rounded bg-[#182135] hover:bg-[#22304c] text-[10px] text-slate-300 cursor-pointer">Scan</button>
                </div>
              </td>
            </tr>
          </tbody>
        </table>
      </div>
    </div>

    <BroadcastCommandModal
      :is-open="isBroadcastOpen"
      :initial-selected-ids="Array.from(selectedForBroadcast)"
      :online-session-ids="onlineSessionIds"
      @close="isBroadcastOpen = false"
    />

    <AlertWebhookModal
      v-if="isAlertModalOpen"
      :is-open="isAlertModalOpen"
      :session-id="sessionStore.activeTab?.type === 'terminal' ? sessionStore.activeTab.id : ''"
      host-title="Fleet Multi-Server"
      @close="isAlertModalOpen = false"
    />
  </div>
</template>

<script setup lang="ts">
import { ref, computed, watch, onMounted, onUnmounted } from 'vue';
import { Icon } from '@iconify/vue';
import { useVaultStore } from '../stores/vaultStore.js';
import { useSessionStore } from '../stores/sessionStore.js';
import { useDialogStore } from '../stores/dialogStore.js';
import { tauriBridge } from '../services/tauriBridge.js';
import { THRESHOLD_RULES, LEVEL_CLASS, type ThresholdRule } from '../utils/monitoringThresholds.js';
import {
  resolveJumpChain,
  buildFleetSnapshotFromProbe,
  runWithConcurrency,
  isAuthErrorMessage,
  getCachedNearestSslDays,
  formatFleetCsvExport,
  type FleetHostSnapshot,
  type FleetHostStatus,
} from '../utils/fleetManager.js';
import BroadcastCommandModal from './BroadcastCommandModal.vue';
import AlertWebhookModal from './AlertWebhookModal.vue';

const vaultStore = useVaultStore();
const sessionStore = useSessionStore();
const dialogStore = useDialogStore();

const searchQuery = ref('');
const folderFilter = ref('__all__');
const statusFilter = ref<'all' | 'online' | 'offline' | 'attention'>('all');
const viewMode = ref<'grid' | 'table'>('grid');
const autoScanSec = ref(0);
const isGuideOpen = ref(false);
const isScanning = ref(false);
const isBroadcastOpen = ref(false);
const isAlertModalOpen = ref(false);
const selectedForBroadcast = ref<Set<string>>(new Set());

const snapshotMap = ref<Map<string, FleetHostSnapshot>>(new Map());
let scanSeq = 0;
let cancelScan = false;
let autoScanTimer: ReturnType<typeof setInterval> | null = null;

const statusChips = [
  { value: 'all' as const, label: 'Semua' },
  { value: 'online' as const, label: 'Online' },
  { value: 'offline' as const, label: 'Offline' },
  { value: 'attention' as const, label: 'Perlu Perhatian' },
];

const sessionFolders = computed(() =>
  (vaultStore.vault.folders || []).filter((f) => f.type !== 'db'),
);

const snapshots = computed<FleetHostSnapshot[]>(() => {
  return (vaultStore.vault.sessions || []).map((s) => {
    const existing = snapshotMap.value.get(s.id);
    if (existing) {
      return {
        ...existing,
        name: s.name || s.host,
        host: s.host,
        port: s.port,
        folderId: s.folder_id,
        viaJump: Boolean(s.jump_host_id),
        jumpHostId: s.jump_host_id,
        nearestSslDays: existing.nearestSslDays ?? getCachedNearestSslDays(s.id),
      };
    }
    return {
      sessionId: s.id,
      name: s.name || s.host,
      host: s.host,
      port: s.port,
      folderId: s.folder_id,
      viaJump: Boolean(s.jump_host_id),
      jumpHostId: s.jump_host_id,
      status: 'idle',
      nearestSslDays: getCachedNearestSslDays(s.id),
    };
  });
});

const onlineSessionIds = computed(() =>
  snapshots.value.filter((s) => s.status === 'online').map((s) => s.sessionId),
);

const summary = computed(() => {
  const list = snapshots.value;
  return {
    total: list.length,
    online: list.filter((s) => s.status === 'online').length,
    offline: list.filter((s) => s.status === 'offline' || s.status === 'auth_error').length,
    attention: list.filter((s) => s.status === 'online' && s.worstLevel && s.worstLevel !== 'ok').length,
    sslExpiring: list.filter((s) => s.nearestSslDays !== null && s.nearestSslDays !== undefined && s.nearestSslDays < 14).length,
  };
});

const filteredSnapshots = computed(() => {
  const q = searchQuery.value.trim().toLowerCase();
  return snapshots.value.filter((s) => {
    if (folderFilter.value === '__none__' && s.folderId) return false;
    if (folderFilter.value !== '__all__' && folderFilter.value !== '__none__' && s.folderId !== folderFilter.value) return false;
    if (statusFilter.value === 'online' && s.status !== 'online') return false;
    if (statusFilter.value === 'offline' && s.status !== 'offline' && s.status !== 'auth_error') return false;
    if (statusFilter.value === 'attention' && !(s.status === 'online' && s.worstLevel && s.worstLevel !== 'ok')) return false;
    if (!q) return true;
    return s.name.toLowerCase().includes(q) || s.host.toLowerCase().includes(q);
  });
});

function metricTextClass(value: number | undefined, rule: ThresholdRule): string {
  if (value === undefined || !Number.isFinite(value)) return 'text-slate-400';
  if (value >= rule.critical) return LEVEL_CLASS.critical.text;
  if (value >= rule.high) return LEVEL_CLASS.high.text;
  if (value >= rule.warn) return LEVEL_CLASS.warn.text;
  return 'text-emerald-300';
}

function cardBorderClass(snap: FleetHostSnapshot): string {
  if (snap.status === 'offline' || snap.status === 'auth_error') return 'border-rose-800/50';
  if (snap.status === 'online' && snap.worstLevel) return LEVEL_CLASS[snap.worstLevel].border;
  return 'border-[#1f283c]';
}

function statusBadgeClass(status: FleetHostStatus): string {
  if (status === 'online') return 'bg-emerald-950/70 text-emerald-300 border border-emerald-700/50';
  if (status === 'auth_error') return 'bg-amber-950/70 text-amber-300 border border-amber-700/50';
  if (status === 'offline') return 'bg-rose-950/70 text-rose-300 border border-rose-700/50';
  if (status === 'checking') return 'bg-cyan-950/70 text-cyan-300 border border-cyan-700/50';
  return 'bg-slate-800/60 text-slate-400 border border-slate-700';
}

function statusLabel(status: FleetHostStatus): string {
  if (status === 'online') return 'Online';
  if (status === 'auth_error') return 'Auth Error';
  if (status === 'offline') return 'Offline';
  if (status === 'checking') return 'Memindai';
  return 'Belum Discan';
}

function toggleBroadcastSelect(id: string) {
  const next = new Set(selectedForBroadcast.value);
  if (next.has(id)) next.delete(id);
  else next.add(id);
  selectedForBroadcast.value = next;
}

function getActiveTabIdForSession(sessionId: string): string | null {
  const tab = sessionStore.tabs.find(
    (t) => t.type === 'terminal' && t.sessionConfig.id === sessionId && t.connected,
  );
  return tab ? tab.id : null;
}

function setSnapshot(snap: FleetHostSnapshot) {
  const next = new Map(snapshotMap.value);
  next.set(snap.sessionId, snap);
  snapshotMap.value = next;
}

async function probeSession(sessionId: string, activeSeq: number) {
  const session = vaultStore.vault.sessions.find((s) => s.id === sessionId);
  if (!session || activeSeq !== scanSeq || cancelScan) return;

  const base: FleetHostSnapshot = {
    sessionId: session.id,
    name: session.name || session.host,
    host: session.host,
    port: session.port,
    folderId: session.folder_id,
    viaJump: Boolean(session.jump_host_id),
    jumpHostId: session.jump_host_id,
    status: 'checking',
    nearestSslDays: getCachedNearestSslDays(session.id),
  };
  setSnapshot(base);

  try {
    const jumpRes = resolveJumpChain(session, vaultStore.vault.sessions, vaultStore.vault.keys);
    if (jumpRes.error) throw new Error(jumpRes.error);

    let keyItem = undefined;
    if (session.auth_type === 'key' && session.key_id) {
      keyItem = vaultStore.vault.keys.find((k) => k.id === session.key_id);
      if (!keyItem) throw new Error('SSH Key tidak ditemukan di Vault.');
    }

    const res = await tauriBridge.sshFleetProbe({
      activeSessionId: getActiveTabIdForSession(session.id),
      host: session.host,
      port: session.port,
      username: session.username,
      password: session.auth_type === 'password' ? session.password || null : null,
      privateKey: keyItem?.private_key || null,
      passphrase: keyItem?.passphrase || null,
      jumpHops: jumpRes.hops,
    });

    if (activeSeq !== scanSeq) return;
    setSnapshot(
      buildFleetSnapshotFromProbe(base, res.metrics, res.latency_ms, res.reused_active),
    );
  } catch (err: any) {
    if (activeSeq !== scanSeq) return;
    setSnapshot({
      ...base,
      status: isAuthErrorMessage(err) ? 'auth_error' : 'offline',
      error: String(err),
      lastCheckedAt: Date.now(),
    });
  }
}

async function probeSingle(sessionId: string) {
  const seq = scanSeq;
  await probeSession(sessionId, seq);
}

async function scanAll() {
  if (isScanning.value) return;
  const targets = filteredSnapshots.value.map((s) => s.sessionId);
  if (targets.length === 0) return;

  const seq = ++scanSeq;
  isScanning.value = true;
  cancelScan = false;

  try {
    await runWithConcurrency(
      targets,
      {
        concurrency: 4,
        perBucketMax: 2,
        getBucketKey: (sid) => vaultStore.vault.sessions.find((s) => s.id === sid)?.jump_host_id || null,
        isCancelled: () => cancelScan || seq !== scanSeq,
      },
      async (sid) => {
        await probeSession(sid, seq);
      },
    );
  } finally {
    if (seq === scanSeq) isScanning.value = false;
  }
}

function stopScan() {
  cancelScan = true;
  isScanning.value = false;
  scanSeq += 1;
}

function openTerminal(sessionId: string) {
  const s = vaultStore.vault.sessions.find((x) => x.id === sessionId);
  if (s) sessionStore.openSession(s, false);
}

function openSftp(sessionId: string) {
  const s = vaultStore.vault.sessions.find((x) => x.id === sessionId);
  if (s) sessionStore.openSftpTab(undefined, s);
}

function openMonitoring(sessionId: string) {
  const activeTabId = getActiveTabIdForSession(sessionId);
  if (!activeTabId) {
    dialogStore.showToast('Buka koneksi terminal SSH server ini terlebih dahulu untuk monitoring live.', 'info');
    return;
  }
  const s = vaultStore.vault.sessions.find((x) => x.id === sessionId);
  tauriBridge.openMonitoringWindow(activeTabId, s ? `${s.username}@${s.host}` : undefined, sessionId).catch((e) => {
    dialogStore.showToast(`Gagal membuka monitoring: ${e}`, 'error');
  });
}

async function exportCsv() {
  try {
    const csv = formatFleetCsvExport(filteredSnapshots.value);
    await navigator.clipboard.writeText(csv);
    dialogStore.showToast('Ringkasan Fleet (CSV) disalin ke clipboard.', 'success');
  } catch {
    dialogStore.showToast('Gagal menyalin CSV.', 'error');
  }
}

function restartAutoScanTimer() {
  if (autoScanTimer) {
    clearInterval(autoScanTimer);
    autoScanTimer = null;
  }
  if (autoScanSec.value > 0) {
    autoScanTimer = setInterval(() => {
      if (typeof document !== 'undefined' && document.hidden) return;
      if (!isScanning.value && vaultStore.isUnlocked) {
        void scanAll();
      }
    }, autoScanSec.value * 1000);
  }
}

watch(autoScanSec, restartAutoScanTimer);

watch(
  () => vaultStore.vault.sessions,
  (sessions) => {
    const validIds = new Set((sessions || []).map((s) => s.id));
    let selChanged = false;
    const nextSel = new Set<string>();
    for (const id of selectedForBroadcast.value) {
      if (validIds.has(id)) nextSel.add(id);
      else selChanged = true;
    }
    if (selChanged) selectedForBroadcast.value = nextSel;

    let snapChanged = false;
    const nextSnap = new Map<string, FleetHostSnapshot>();
    for (const [id, snap] of snapshotMap.value.entries()) {
      if (validIds.has(id)) nextSnap.set(id, snap);
      else snapChanged = true;
    }
    if (snapChanged) snapshotMap.value = nextSnap;
  },
);

onMounted(() => {
  restartAutoScanTimer();
});

onUnmounted(() => {
  cancelScan = true;
  if (autoScanTimer) {
    clearInterval(autoScanTimer);
    autoScanTimer = null;
  }
});
</script>
