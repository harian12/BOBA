<template>
  <div
    v-if="isOpen"
    class="fixed inset-0 bg-boba-950/80 backdrop-blur-sm z-50 flex items-center justify-center p-4 select-none animate-in fade-in duration-150"
    @click.self="!isCopyingClipboard && $emit('close')"
  >
    <div class="bg-boba-900 border border-boba-700 rounded-xl max-w-2xl w-full p-6 shadow-2xl space-y-4 max-h-[92vh] flex flex-col font-sans">
      <!-- Header -->
      <div class="flex items-center justify-between border-b border-boba-800 pb-3 shrink-0">
        <div class="flex items-center space-x-2.5">
          <div class="w-8 h-8 rounded-lg bg-sky-500/10 border border-sky-500/30 flex items-center justify-center text-sky-400">
            <Icon icon="lucide:database-backup" class="w-4 h-4" />
          </div>
          <div>
            <div class="flex items-center space-x-2">
              <h3 class="text-base font-bold text-slate-100">Database Dump Wizard</h3>
              <span class="px-1.5 py-0.5 rounded bg-emerald-500/15 border border-emerald-500/30 text-emerald-300 text-[10px] font-semibold">
                Background Stream
              </span>
            </div>
            <p class="text-[11px] text-slate-400">
              Berjalan di background — Anda bebas tetap menjalankan query, pindah tab, atau membuka SSH saat dump diproses
            </p>
          </div>
        </div>
        <button
          @click="!isCopyingClipboard && $emit('close')"
          :disabled="isCopyingClipboard"
          class="w-7 h-7 flex items-center justify-center rounded-lg text-slate-400 hover:text-slate-100 hover:bg-boba-800 transition text-sm disabled:opacity-40"
        >
          ✕
        </button>
      </div>

      <!-- Info Banner jika sudah ada proses dump di background -->
      <div
        v-if="dumpQueueStore.hasRunningJobs"
        class="px-3 py-2 bg-sky-950/60 border border-sky-500/40 rounded-lg flex items-center justify-between text-xs shrink-0"
      >
        <div class="flex items-center space-x-2 text-sky-200 truncate">
          <Icon icon="lucide:loader-2" class="w-3.5 h-3.5 text-sky-400 animate-spin shrink-0" />
          <span class="truncate">
            Ada <strong>{{ dumpQueueStore.runningJobs.length }}</strong> proses dump sedang berjalan di background ({{ dumpQueueStore.overallPercent }}%). Anda tetap bisa menambah antrean dump baru.
          </span>
        </div>
        <button
          type="button"
          @click="dumpQueueStore.showTray(true); $emit('close')"
          class="ml-2 px-2.5 py-1 rounded bg-sky-600/30 hover:bg-sky-600 border border-sky-500/40 text-sky-200 hover:text-white text-[11px] font-medium transition shrink-0"
        >
          Lihat Progress
        </button>
      </div>

      <!-- Target Database Summary -->
      <div class="p-2.5 bg-boba-950/70 border border-boba-800 rounded-lg flex items-center justify-between text-xs font-mono shrink-0">
        <div class="flex items-center space-x-2 truncate">
          <span class="px-1.5 py-0.5 rounded bg-sky-950 border border-sky-700/60 text-sky-300 text-[10px] uppercase font-bold shrink-0">
            {{ dbConfig?.engine || 'SQL' }}
          </span>
          <span class="text-slate-200 font-bold truncate">
            {{ activeDb || dbConfig?.database || 'Default Database' }}
          </span>
        </div>
        <div class="flex items-center space-x-2 text-[11px] shrink-0">
          <span class="text-slate-400">{{ tables.length }} tabel</span>
          <span v-if="selectedEstimatedRows > 0" class="text-sky-300">
            • ~{{ formatNumber(selectedEstimatedRows) }} baris terpilih
          </span>
        </div>
      </div>

      <!-- Body Section (Scrollable) -->
      <div class="space-y-3.5 overflow-y-auto flex-1 pr-1 text-xs">
        <!-- Opsi Format Pembagian File -->
        <div class="space-y-1.5">
          <label class="block text-xs font-semibold text-slate-300">Mode Output Dump:</label>
          <div class="grid grid-cols-2 gap-2 p-1 bg-boba-950 border border-boba-800 rounded-lg">
            <button
              type="button"
              @click="fileSplitMode = 'per_table'"
              :class="[
                'py-1.5 px-2 rounded-md text-[11px] font-medium transition flex items-center justify-center space-x-1.5',
                fileSplitMode === 'per_table'
                  ? 'bg-sky-600 text-white font-semibold shadow'
                  : 'text-slate-400 hover:text-slate-200 hover:bg-boba-900'
              ]"
            >
              <Icon icon="lucide:zap" class="w-3.5 h-3.5" />
              <span>1 File Per Tabel (Turbo Paralel)</span>
            </button>
            <button
              type="button"
              @click="fileSplitMode = 'single'"
              :class="[
                'py-1.5 px-2 rounded-md text-[11px] font-medium transition flex items-center justify-center space-x-1.5',
                fileSplitMode === 'single'
                  ? 'bg-sky-600 text-white font-semibold shadow'
                  : 'text-slate-400 hover:text-slate-200 hover:bg-boba-900'
              ]"
            >
              <Icon icon="lucide:file-text" class="w-3.5 h-3.5" />
              <span>1 File SQL Gabungan</span>
            </button>
          </div>
          <div class="text-[10px] text-slate-400 px-1">
            <span v-if="fileSplitMode === 'per_table'" class="text-sky-300 font-medium">
              Direkomendasikan untuk DB besar: tiap tabel ditulis paralel langsung ke file
              <code class="text-sky-200 font-mono">&lt;db&gt;_&lt;tabel&gt;.sql</code>
              <template v-if="compressGzip">
                lalu dikemas jadi 1 arsip <code class="text-emerald-300 font-mono">&lt;db&gt;_dump.tar.gz</code>
              </template>
              di background.
            </span>
            <span v-else>
              Semua tabel terpilih di-stream langsung ke 1 file <code class="text-slate-300 font-mono">.{{ compressGzip ? 'sql.gz' : 'sql' }}</code> di disk di background.
            </span>
          </div>
        </div>

        <!-- Folder Tujuan (Mode Per-Tabel) -->
        <div v-if="fileSplitMode === 'per_table'" class="space-y-1.5">
          <label class="block text-xs font-semibold text-slate-300">Folder Penyimpanan Hasil Dump:</label>
          <div class="flex items-center space-x-2">
            <input
              v-model="targetOutputFolder"
              type="text"
              placeholder="Pilih atau ketik path folder tujuan..."
              class="flex-1 bg-boba-950 border border-boba-800 focus:border-sky-500 rounded-lg px-3 py-1.5 text-xs text-slate-200 placeholder-slate-500 focus:outline-none transition font-mono"
            />
            <button
              type="button"
              @click="browseTargetFolder"
              class="px-3 py-1.5 bg-boba-800 hover:bg-boba-700 text-slate-200 hover:text-sky-300 rounded-lg text-xs font-medium transition flex items-center space-x-1.5 border border-boba-700/70 shrink-0"
            >
              <Icon icon="lucide:folder-open" class="w-3.5 h-3.5 text-sky-400" />
              <span>Pilih Folder...</span>
            </button>
          </div>
        </div>

        <!-- Opsi Konten Dump -->
        <div class="space-y-1.5">
          <label class="block text-xs font-semibold text-slate-300">Pilihan Konten Ekspor:</label>
          <div class="grid grid-cols-3 gap-2 p-1 bg-boba-950 border border-boba-800 rounded-lg">
            <button
              type="button"
              @click="dumpScope = 'both'"
              :class="[
                'py-1.5 px-2 rounded-md text-[11px] font-medium transition flex items-center justify-center space-x-1.5',
                dumpScope === 'both'
                  ? 'bg-sky-600 text-white font-semibold shadow'
                  : 'text-slate-400 hover:text-slate-200 hover:bg-boba-900'
              ]"
            >
              <Icon icon="lucide:layers" class="w-3.5 h-3.5" />
              <span>Struktur &amp; Data</span>
            </button>
            <button
              type="button"
              @click="dumpScope = 'structure'"
              :class="[
                'py-1.5 px-2 rounded-md text-[11px] font-medium transition flex items-center justify-center space-x-1.5',
                dumpScope === 'structure'
                  ? 'bg-sky-600 text-white font-semibold shadow'
                  : 'text-slate-400 hover:text-slate-200 hover:bg-boba-900'
              ]"
            >
              <Icon icon="lucide:table" class="w-3.5 h-3.5" />
              <span>Hanya Struktur</span>
            </button>
            <button
              type="button"
              @click="dumpScope = 'data'"
              :class="[
                'py-1.5 px-2 rounded-md text-[11px] font-medium transition flex items-center justify-center space-x-1.5',
                dumpScope === 'data'
                  ? 'bg-sky-600 text-white font-semibold shadow'
                  : 'text-slate-400 hover:text-slate-200 hover:bg-boba-900'
              ]"
            >
              <Icon icon="lucide:database" class="w-3.5 h-3.5" />
              <span>Hanya Data</span>
            </button>
          </div>
        </div>

        <!-- Akselerasi & Opsi Ekstra SQL -->
        <div class="grid grid-cols-2 gap-2 text-[11px] text-slate-300">
          <label class="flex items-center space-x-2 bg-boba-950/60 p-2 rounded-lg border border-boba-800/80 cursor-pointer hover:bg-boba-950 transition">
            <input
              v-model="dropTableIfExists"
              type="checkbox"
              class="rounded border-boba-700 bg-boba-900 text-sky-500 focus:ring-0 focus:ring-offset-0"
            />
            <span>Sertakan <code class="text-sky-300">DROP TABLE IF EXISTS</code></span>
          </label>
          <label class="flex items-center space-x-2 bg-boba-950/60 p-2 rounded-lg border border-boba-800/80 cursor-pointer hover:bg-boba-950 transition">
            <input
              v-model="disableFkChecks"
              type="checkbox"
              class="rounded border-boba-700 bg-boba-900 text-sky-500 focus:ring-0 focus:ring-offset-0"
            />
            <span>Matikan Foreign Key Checks</span>
          </label>
          <label class="flex items-center space-x-2 bg-boba-950/60 p-2 rounded-lg border border-boba-800/80 cursor-pointer hover:bg-boba-950 transition">
            <input
              v-model="compressGzip"
              type="checkbox"
              class="rounded border-boba-700 bg-boba-900 text-emerald-500 focus:ring-0 focus:ring-offset-0"
            />
            <span>Kompresi Gzip Cepat (<code class="text-emerald-300">{{ fileSplitMode === 'per_table' ? '.tar.gz' : '.sql.gz' }}</code>)</span>
          </label>
          <div class="flex items-center justify-between bg-boba-950/60 px-2.5 py-1.5 rounded-lg border border-boba-800/80">
            <span class="text-slate-300 flex items-center space-x-1.5" title="Jumlah koneksi streaming paralel untuk multi-tabel & pemecahan PK tabel besar">
              <Icon icon="lucide:cpu" class="w-3.5 h-3.5 text-sky-400" />
              <span>Parallel Workers:</span>
            </span>
            <select
              v-model.number="concurrency"
              :disabled="isSqlite"
              class="bg-boba-900 border border-boba-700 rounded px-2 py-0.5 text-[11px] font-mono text-sky-300 focus:outline-none focus:border-sky-500 disabled:opacity-50"
            >
              <option :value="1">1x</option>
              <option :value="2">2x</option>
              <option :value="4">4x (Cepat)</option>
              <option :value="6">6x (Turbo)</option>
              <option :value="8">8x (Maks)</option>
              <option :value="12">12x (Ekstrem)</option>
            </select>
          </div>
          <div class="flex items-center justify-between bg-boba-950/60 px-2.5 py-1.5 rounded-lg border border-boba-800/80">
            <span class="text-slate-300 flex items-center space-x-1.5" title="Jumlah baris per satu perintah INSERT INTO ... VALUES">
              <Icon icon="lucide:list-plus" class="w-3.5 h-3.5 text-emerald-400" />
              <span>Batch Rows:</span>
            </span>
            <select
              v-model.number="batchRows"
              class="bg-boba-900 border border-boba-700 rounded px-2 py-0.5 text-[11px] font-mono text-emerald-300 focus:outline-none focus:border-sky-500"
            >
              <option :value="1000">1.000</option>
              <option :value="2000">2.000 (Default)</option>
              <option :value="5000">5.000 (Cepat)</option>
              <option :value="10000">10.000 (Turbo)</option>
            </select>
          </div>
          <div class="flex items-center justify-between bg-boba-950/60 px-2.5 py-1.5 rounded-lg border border-boba-800/80">
            <span class="text-slate-300 flex items-center space-x-1.5" title="Batas ukuran per perintah INSERT (pastikan di bawah max_allowed_packet server tujuan)">
              <Icon icon="lucide:file-code" class="w-3.5 h-3.5 text-amber-400" />
              <span>Max INSERT:</span>
            </span>
            <select
              v-model.number="maxStatementMb"
              class="bg-boba-900 border border-boba-700 rounded px-2 py-0.5 text-[11px] font-mono text-amber-300 focus:outline-none focus:border-sky-500"
            >
              <option :value="1">1 MB (Aman)</option>
              <option :value="2">2 MB (Default)</option>
              <option :value="4">4 MB (Cepat)</option>
              <option :value="8">8 MB (Turbo)</option>
            </select>
          </div>
        </div>

        <!-- Pemilihan Tabel (Filter, Sort & Checklist) -->
        <div class="space-y-2">
          <div class="flex items-center justify-between">
            <div class="flex items-center space-x-2">
              <label class="block text-xs font-semibold text-slate-300">
                Pilih Tabel:
              </label>
              <button
                type="button"
                @click="sortByLargest = !sortByLargest"
                class="px-2 py-0.5 rounded bg-boba-950 border border-boba-800 hover:border-boba-700 text-[10px] text-slate-300 flex items-center space-x-1 transition"
                title="Urutkan berdasarkan jumlah baris atau abjad"
              >
                <Icon :icon="sortByLargest ? 'lucide:arrow-down-wide-narrow' : 'lucide:arrow-down-a-z'" class="w-3 h-3 text-sky-400" />
                <span>{{ sortByLargest ? 'Terbesar Dulu' : 'Urut Nama' }}</span>
              </button>
            </div>
            <div class="flex items-center space-x-2 text-[11px]">
              <button
                type="button"
                @click="selectAllFilteredTables"
                class="text-sky-400 hover:text-sky-300 font-medium transition"
              >
                Pilih Semua
              </button>
              <span class="text-slate-600">•</span>
              <button
                type="button"
                @click="deselectAllTables"
                class="text-slate-400 hover:text-slate-200 transition"
              >
                Batal Pilih
              </button>
              <span
                class="px-2 py-0.5 bg-boba-800 rounded font-mono text-[10px]"
                :class="selectedTableNames.length > 0 ? 'text-sky-300 font-bold' : 'text-slate-400'"
              >
                {{ selectedTableNames.length }}/{{ tables.length }}
              </span>
            </div>
          </div>

          <!-- Input Filter Pencarian Tabel -->
          <div class="relative">
            <Icon icon="lucide:search" class="w-3.5 h-3.5 text-slate-500 absolute left-2.5 top-2.5 pointer-events-none" />
            <input
              v-model="tableFilter"
              type="text"
              placeholder="Cari nama tabel..."
              class="w-full bg-boba-950 border border-boba-800 focus:border-sky-500 rounded-lg pl-8 pr-3 py-1.5 text-xs text-slate-200 placeholder-slate-500 focus:outline-none transition font-mono"
            />
          </div>

          <!-- Daftar Tabel Ber-checkbox -->
          <div class="max-h-44 overflow-y-auto bg-boba-950 border border-boba-800 rounded-lg divide-y divide-boba-850 p-1 font-mono text-xs">
            <label
              v-for="tbl in filteredTables"
              :key="tbl.name"
              class="flex items-center justify-between px-2.5 py-1.5 hover:bg-boba-900 rounded cursor-pointer transition select-none group"
            >
              <div class="flex items-center space-x-2.5 truncate">
                <input
                  type="checkbox"
                  :value="tbl.name"
                  v-model="selectedTableNames"
                  class="rounded border-boba-700 bg-boba-900 text-sky-500 focus:ring-0 focus:ring-offset-0"
                />
                <Icon
                  :icon="tbl.table_type === 'VIEW' ? 'lucide:eye' : 'lucide:table'"
                  class="w-3.5 h-3.5 text-slate-400 group-hover:text-sky-400 shrink-0"
                />
                <span class="truncate text-slate-200 group-hover:text-white font-medium">{{ tbl.name }}</span>
              </div>
              <span
                class="text-[10px] font-sans shrink-0 ml-2"
                :class="(tbl.row_count || 0) >= 100000 ? 'text-amber-300 font-semibold' : 'text-slate-500'"
              >
                {{ tbl.row_count !== undefined && tbl.row_count !== null ? `~${formatNumber(tbl.row_count)} baris` : `${tbl.columns?.length || 0} kolom` }}
              </span>
            </label>
            <div v-if="filteredTables.length === 0" class="text-center py-4 text-slate-500 text-xs font-sans">
              Tidak ada tabel yang cocok dengan pencarian.
            </div>
          </div>
        </div>
      </div>

      <!-- Footer Actions -->
      <div class="flex items-center justify-between border-t border-boba-800 pt-3 shrink-0">
        <div class="flex items-center space-x-3">
          <button
            type="button"
            :disabled="isCopyingClipboard"
            @click="$emit('close')"
            class="px-4 py-1.5 bg-boba-800 hover:bg-boba-700 text-slate-300 hover:text-white rounded-lg text-xs transition disabled:opacity-40"
          >
            Tutup
          </button>

          <button
            type="button"
            @click="logViewerStore.open({ initialFilter: 'dump', title: 'Log Aktivitas & Error Dump' })"
            class="px-2.5 py-1.5 bg-boba-950 hover:bg-boba-800 border border-boba-800 text-slate-300 hover:text-sky-300 rounded-lg text-xs transition flex items-center space-x-1"
            title="Lihat log error & diagnostik dump di dalam BOBA"
          >
            <Icon icon="lucide:scroll-text" class="w-3.5 h-3.5 text-sky-400" />
            <span>Log</span>
          </button>

          <label class="flex items-center space-x-1.5 text-[11px] text-slate-400 cursor-pointer hover:text-slate-200">
            <input
              v-model="revealWhenDone"
              type="checkbox"
              class="rounded border-boba-700 bg-boba-900 text-sky-500 focus:ring-0 focus:ring-offset-0"
            />
            <span>Buka folder saat selesai</span>
          </label>
        </div>

        <div class="flex items-center space-x-2">
          <button
            v-if="fileSplitMode === 'single' && !compressGzip"
            type="button"
            @click="copyDumpToClipboard"
            :disabled="isCopyingClipboard || selectedTableNames.length === 0"
            class="px-3 py-1.5 bg-boba-800 hover:bg-boba-700 text-slate-200 hover:text-sky-300 rounded-lg text-xs font-medium transition flex items-center space-x-1.5 border border-boba-700/60 disabled:opacity-40"
            title="Salin script SQL ke clipboard (khusus dump kecil)"
          >
            <Icon :icon="isCopyingClipboard ? 'lucide:loader-2' : 'lucide:clipboard-copy'" :class="['w-3.5 h-3.5 text-sky-400', isCopyingClipboard ? 'animate-spin' : '']" />
            <span>{{ isCopyingClipboard ? 'Menyalin...' : 'Salin SQL' }}</span>
          </button>
          <button
            type="button"
            @click="executeExportDump"
            :disabled="isCopyingClipboard || selectedTableNames.length === 0"
            class="px-4 py-1.5 bg-emerald-600 hover:bg-emerald-500 text-white rounded-lg text-xs font-semibold transition flex items-center space-x-1.5 shadow-md hover:shadow-emerald-600/30 disabled:opacity-40 disabled:hover:shadow-none"
          >
            <Icon :icon="fileSplitMode === 'per_table' ? 'lucide:zap' : 'lucide:download'" class="w-3.5 h-3.5" />
            <span>
              {{
                fileSplitMode === 'per_table'
                  ? `Jalankan di Background (${selectedTableNames.length} Tabel${compressGzip ? ' → .tar.gz' : ''})`
                  : `Ekspor di Background (.${compressGzip ? 'sql.gz' : 'sql'})`
              }}
            </span>
          </button>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, watch } from 'vue';
import { Icon } from '@iconify/vue';
import { useDialogStore } from '../stores/dialogStore.js';
import { useDbDumpQueueStore } from '../stores/dbDumpQueueStore.js';
import { useLogViewerStore } from '../stores/logViewerStore.js';
import { tauriBridge } from '../services/tauriBridge.js';
import { quoteIdent, sqlLiteral } from '../utils/dbmsSql.js';
import type { DbConnectionConfig, DbTableMeta } from '../types/index.js';

const props = defineProps<{
  isOpen: boolean;
  dbConfig?: DbConnectionConfig | null;
  activeDb?: string;
  tables: DbTableMeta[];
  initialSelectedTable?: string;
}>();

const emit = defineEmits<{
  (e: 'close'): void;
}>();

const dialogStore = useDialogStore();
const dumpQueueStore = useDbDumpQueueStore();
const logViewerStore = useLogViewerStore();

const fileSplitMode = ref<'single' | 'per_table'>('per_table');
const dumpScope = ref<'both' | 'structure' | 'data'>('both');
const dropTableIfExists = ref(true);
const disableFkChecks = ref(true);
const compressGzip = ref(false);
const concurrency = ref<number>(4);
const batchRows = ref<number>(2000);
const maxStatementMb = ref<number>(2);
const revealWhenDone = ref(false);
const sortByLargest = ref(true);

const targetOutputFolder = ref('');
const baseDownloadDir = ref('');

const selectedTableNames = ref<string[]>([]);
const tableFilter = ref('');
const isCopyingClipboard = ref(false);

const isSqlite = computed(() => (props.dbConfig?.engine || '').toLowerCase() === 'sqlite');

const filteredTables = computed(() => {
  const q = tableFilter.value.trim().toLowerCase();
  const list = q
    ? props.tables.filter(t => t.name.toLowerCase().includes(q))
    : [...props.tables];

  if (sortByLargest.value) {
    list.sort((a, b) => (b.row_count || 0) - (a.row_count || 0) || a.name.localeCompare(b.name));
  } else {
    list.sort((a, b) => a.name.localeCompare(b.name));
  }
  return list;
});

const selectedEstimatedRows = computed(() => {
  const selectedSet = new Set(selectedTableNames.value);
  let sum = 0;
  for (const t of props.tables) {
    if (selectedSet.has(t.name) && t.row_count && t.row_count > 0) {
      sum += t.row_count;
    }
  }
  return sum;
});

function formatNumber(n: number): string {
  return Number(n || 0).toLocaleString('id-ID');
}

function sanitizePart(raw: string): string {
  return raw.replace(/[<>:"/\\|?*\x00-\x1F]/g, '_').trim() || 'database';
}

function buildTimestamp(): string {
  const d = new Date();
  const pad = (v: number) => String(v).padStart(2, '0');
  return `${d.getFullYear()}${pad(d.getMonth() + 1)}${pad(d.getDate())}_${pad(d.getHours())}${pad(d.getMinutes())}${pad(d.getSeconds())}`;
}

async function ensureDefaultFolder() {
  try {
    if (!baseDownloadDir.value) {
      baseDownloadDir.value = await tauriBridge.getDownloadDir();
    }
    const sep = baseDownloadDir.value.includes('\\') ? '\\' : '/';
    const dbName = sanitizePart(props.activeDb || props.dbConfig?.database || 'database');
    targetOutputFolder.value = `${baseDownloadDir.value}${sep}BOBA_Dumps${sep}${dbName}_${buildTimestamp()}`;
  } catch {
    targetOutputFolder.value = '';
  }
}

watch(
  () => props.isOpen,
  async (open) => {
    if (open) {
      tableFilter.value = '';
      isCopyingClipboard.value = false;

      if (props.initialSelectedTable) {
        selectedTableNames.value = [props.initialSelectedTable];
        fileSplitMode.value = 'per_table';
      } else {
        selectedTableNames.value = props.tables.map(t => t.name);
        fileSplitMode.value = 'per_table';
      }

      if (isSqlite.value) {
        concurrency.value = 1;
      } else if (concurrency.value < 2) {
        concurrency.value = 4;
      }

      await ensureDefaultFolder();
    }
  }
);

function selectAllFilteredTables() {
  const existing = new Set(selectedTableNames.value);
  for (const t of filteredTables.value) {
    existing.add(t.name);
  }
  selectedTableNames.value = Array.from(existing);
}

function deselectAllTables() {
  selectedTableNames.value = [];
}

async function browseTargetFolder() {
  try {
    const picked = await tauriBridge.fsPickFolder(
      targetOutputFolder.value || baseDownloadDir.value || undefined,
      'Pilih Folder Tujuan Database Dump'
    );
    if (picked) {
      targetOutputFolder.value = picked;
    }
  } catch (err: any) {
    dialogStore.showToast(`Gagal membuka dialog folder: ${err?.message || err}`, 'error', 3000);
  }
}

async function executeExportDump() {
  if (selectedTableNames.value.length === 0) {
    dialogStore.showToast('Pilih minimal satu tabel untuk di-dump', 'warning', 2500);
    return;
  }
  if (!props.dbConfig) return;

  const rawDbName = props.activeDb || props.dbConfig.database || 'database';
  const dbName = sanitizePart(rawDbName);
  const includeStructure = dumpScope.value === 'both' || dumpScope.value === 'structure';
  const includeData = dumpScope.value === 'both' || dumpScope.value === 'data';

  let outputPath = '';

  if (fileSplitMode.value === 'per_table') {
    outputPath = targetOutputFolder.value.trim();
    if (!outputPath) {
      const picked = await tauriBridge.fsPickFolder(
        baseDownloadDir.value || undefined,
        'Pilih Folder Tujuan untuk Menyimpan File SQL Per Tabel'
      );
      if (!picked) return;
      outputPath = picked;
      targetOutputFolder.value = picked;
    }
  } else {
    const ext = compressGzip.value ? 'sql.gz' : 'sql';
    const singlePrefix = selectedTableNames.value.length === 1
      ? `${dbName}_${sanitizePart(selectedTableNames.value[0]!)}`
      : `${dbName}_dump`;
    const defaultFileName = `${singlePrefix}_${buildTimestamp()}.${ext}`;
    const pickedFile = await tauriBridge.fsPickSaveFile(
      defaultFileName,
      baseDownloadDir.value || undefined,
      'Simpan File Database Dump',
      compressGzip.value
    );
    if (!pickedFile) return;
    outputPath = pickedFile;
  }

  const metaMap = new Map<string, DbTableMeta>();
  for (const t of props.tables) {
    metaMap.set(t.name, t);
  }

  const tableHints = selectedTableNames.value.map(name => ({
    name,
    estimatedRows: metaMap.get(name)?.row_count ?? null,
  }));

  const dumpId = `dump_${Date.now()}_${Math.random().toString(36).slice(2, 7)}`;

  await dumpQueueStore.dispatchDump({
    config: { ...props.dbConfig },
    request: {
      dumpId,
      selectedDb: props.activeDb || props.dbConfig.database || null,
      tables: tableHints,
      splitMode: fileSplitMode.value,
      outputPath,
      includeStructure,
      includeData,
      dropTableIfExists: dropTableIfExists.value,
      disableFkChecks: disableFkChecks.value,
      compressGzip: compressGzip.value,
      concurrency: isSqlite.value ? 1 : concurrency.value,
      batchRows: batchRows.value,
      maxStatementBytes: maxStatementMb.value * 1024 * 1024,
      resume: true,
      autoRetryCount: 5,
    },
    databaseName: rawDbName,
    revealWhenDone: revealWhenDone.value,
    openFloatingTray: true,
  });

  dialogStore.showToast(
    `Dump "${rawDbName}" (${tableHints.length} tabel) berjalan di background.`,
    'info',
    2500
  );

  // Langsung tutup modal agar pengguna bebas lanjut bekerja di tab DBMS / Terminal / SFTP
  emit('close');
}

async function dumpSingleTablePreviewSql(
  tableName: string,
  engine: string,
  includeStructure: boolean,
  includeData: boolean
): Promise<{ sql: string; rowCount: number }> {
  const tableMeta = props.tables.find(t => t.name === tableName);
  const chunks: string[] = [];
  let rowCount = 0;

  chunks.push(`-- -------------------------------------------------------------`);
  chunks.push(`-- Table: ${quoteIdent(engine, tableName)}`);
  chunks.push(`-- -------------------------------------------------------------\n`);

  if (dropTableIfExists.value && includeStructure) {
    chunks.push(`DROP TABLE IF EXISTS ${quoteIdent(engine, tableName)};\n`);
  }

  if (includeStructure) {
    let ddlGenerated = false;
    if (engine === 'mysql' || engine === 'mariadb') {
      try {
        const showCreate = await tauriBridge.dbmsExecuteQuery(
          props.dbConfig!,
          props.activeDb,
          `SHOW CREATE TABLE ${quoteIdent(engine, tableName)};`
        );
        if (showCreate?.[0]?.rows?.[0]?.[1]) {
          chunks.push(`${showCreate[0].rows[0][1]};\n`);
          ddlGenerated = true;
        }
      } catch {
        // Fallback
      }
    } else if (engine === 'sqlite') {
      try {
        const sqliteMaster = await tauriBridge.dbmsExecuteQuery(
          props.dbConfig!,
          props.activeDb,
          `SELECT sql FROM sqlite_master WHERE type='table' AND name=${sqlLiteral(engine, tableName)};`
        );
        if (sqliteMaster?.[0]?.rows?.[0]?.[0]) {
          chunks.push(`${sqliteMaster[0].rows[0][0]};\n`);
          ddlGenerated = true;
        }
      } catch {
        // Fallback
      }
    }

    if (!ddlGenerated && tableMeta?.columns && tableMeta.columns.length > 0) {
      const colDefs = tableMeta.columns.map(c => {
        let def = `  ${quoteIdent(engine, c.name)} ${c.data_type.toUpperCase()}`;
        if (!c.is_nullable) def += ' NOT NULL';
        if (c.default_value) def += ` DEFAULT ${c.default_value}`;
        if (c.is_primary_key) def += ' PRIMARY KEY';
        return def;
      }).join(',\n');
      chunks.push(`CREATE TABLE ${quoteIdent(engine, tableName)} (\n${colDefs}\n);\n`);
    }
  }

  if (includeData) {
    const dataRes = await tauriBridge.dbmsExecuteQuery(
      props.dbConfig!,
      props.activeDb,
      `SELECT * FROM ${quoteIdent(engine, tableName)} LIMIT 5000;`
    );
    const qRes = dataRes?.[0];
    if (qRes?.rows && qRes.rows.length > 0) {
      const cols = qRes.columns;
      const colList = cols.map(c => quoteIdent(engine, c)).join(', ');
      for (let b = 0; b < qRes.rows.length; b += 250) {
        const batch = qRes.rows.slice(b, b + 250);
        const valList = batch.map(r => `  (${r.map(v => sqlLiteral(engine, v)).join(', ')})`).join(',\n');
        chunks.push(`INSERT INTO ${quoteIdent(engine, tableName)} (${colList}) VALUES\n${valList};\n`);
      }
      rowCount += qRes.rows.length;
    }
  }

  return { sql: chunks.join('\n'), rowCount };
}

async function copyDumpToClipboard() {
  if (selectedTableNames.value.length === 0 || !props.dbConfig) return;

  const includeData = dumpScope.value === 'both' || dumpScope.value === 'data';
  if (includeData && selectedEstimatedRows.value > 25000) {
    dialogStore.showToast(
      'Data terlalu besar untuk disalin ke Clipboard (>25.000 baris). Gunakan tombol Ekspor Background ke disk.',
      'warning',
      4000
    );
    return;
  }

  const engine = (props.dbConfig.engine || 'mysql').toLowerCase();
  const includeStructure = dumpScope.value === 'both' || dumpScope.value === 'structure';
  const totalTables = selectedTableNames.value.length;

  isCopyingClipboard.value = true;

  try {
    const dumpChunks: string[] = [];
    let totalRowsDumped = 0;

    for (let idx = 0; idx < totalTables; idx++) {
      const tableName = selectedTableNames.value[idx];
      if (!tableName) continue;
      const tableData = await dumpSingleTablePreviewSql(tableName, engine, includeStructure, includeData);
      totalRowsDumped += tableData.rowCount;
      dumpChunks.push(tableData.sql);
    }

    await navigator.clipboard.writeText(dumpChunks.join('\n'));
    dialogStore.showToast(
      `Script SQL disalin ke clipboard (${totalTables} tabel, ${formatNumber(totalRowsDumped)} baris)`,
      'success',
      3000
    );
  } catch (err: any) {
    dialogStore.showToast(`Gagal menyalin ke clipboard: ${err?.message || err}`, 'error', 3000);
  } finally {
    isCopyingClipboard.value = false;
  }
}
</script>
