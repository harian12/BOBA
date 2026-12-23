<template>
  <div v-if="isOpen" class="fixed inset-0 bg-boba-950/80 backdrop-blur-sm z-50 flex items-center justify-center p-4 select-none animate-in fade-in duration-150">
    <div class="bg-boba-900 border border-boba-700 rounded-xl max-w-2xl w-full p-6 shadow-2xl space-y-4 max-h-[90vh] overflow-y-auto font-sans">
      <!-- Header -->
      <div class="flex items-center justify-between border-b border-boba-800 pb-3">
        <div class="flex items-center space-x-2.5">
          <div class="w-8 h-8 rounded-lg bg-sky-500/10 border border-sky-500/30 flex items-center justify-center text-sky-400">
            <Icon icon="lucide:file-up" class="w-4 h-4" />
          </div>
          <div>
            <h3 class="text-base font-bold text-slate-100">Data &amp; Script Importer Wizard</h3>
            <p class="text-[11px] text-slate-400">Import streaming untuk file SQL (.tar.gz / .sql / .sql.gz) atau CSV (.csv / .csv.gz)</p>
          </div>
        </div>
        <button
          @click="requestClose"
          class="w-7 h-7 flex items-center justify-center rounded-lg text-slate-400 hover:text-slate-100 hover:bg-boba-800 transition text-sm"
        >
          ✕
        </button>
      </div>

      <!-- Mode Selector -->
      <div class="grid grid-cols-2 gap-2 p-1 bg-boba-950 border border-boba-800 rounded-lg">
        <button
          type="button"
          :disabled="importBusy"
          @click="switchMode('sql')"
          :class="[
            'py-2 rounded-md text-xs font-semibold transition flex items-center justify-center space-x-2 disabled:opacity-50',
            importMode === 'sql'
              ? 'bg-sky-600 text-white shadow-md'
              : 'text-slate-400 hover:text-slate-200 hover:bg-boba-900'
          ]"
        >
          <Icon icon="lucide:file-code" class="w-4 h-4" />
          <span>Import File SQL (.sql)</span>
        </button>
        <button
          type="button"
          :disabled="importBusy"
          @click="switchMode('csv')"
          :class="[
            'py-2 rounded-md text-xs font-semibold transition flex items-center justify-center space-x-2 disabled:opacity-50',
            importMode === 'csv'
              ? 'bg-sky-600 text-white shadow-md'
              : 'text-slate-400 hover:text-slate-200 hover:bg-boba-900'
          ]"
        >
          <Icon icon="lucide:file-spreadsheet" class="w-4 h-4" />
          <span>Import File CSV (.csv)</span>
        </button>
      </div>

      <!-- MODE 1: SQL Script Importer (streaming, dijalankan di backend) -->
      <div v-if="importMode === 'sql'" class="space-y-3">
        <div class="space-y-1">
          <label class="block text-xs font-semibold text-slate-300">Pilih File Script SQL (.tar.gz, .sql, atau .sql.gz):</label>
          <div class="flex space-x-2">
            <input
              :value="sqlFilePath"
              type="text"
              placeholder="Pilih file .tar.gz / .sql / .sql.gz..."
              readonly
              @click="browseSqlFile"
              class="flex-1 bg-boba-950 border border-boba-700 rounded-lg px-3 py-1.5 text-xs text-slate-100 font-mono cursor-pointer"
            />
            <button
              type="button"
              :disabled="importBusy"
              @click="browseSqlFile"
              class="px-3 py-1.5 bg-boba-800 hover:bg-boba-700 disabled:opacity-50 text-slate-200 rounded-lg text-xs font-medium transition flex items-center space-x-1.5"
            >
              <Icon icon="lucide:folder-open" class="w-3.5 h-3.5 text-sky-400" />
              <span>Browse</span>
            </button>
          </div>
          <p v-if="activeFileSize" class="text-[11px] text-slate-500">
            Ukuran file: {{ formatBytes(activeFileSize) }} - dibaca bertahap, tidak dimuat penuh ke memori.
          </p>
        </div>
      </div>

      <!-- MODE 2: CSV Data Importer (streaming, dijalankan di backend) -->
      <div v-else-if="importMode === 'csv'" class="space-y-3">
        <div class="space-y-1">
          <label class="block text-xs font-semibold text-slate-300">Pilih File CSV (.csv atau .csv.gz):</label>
          <div class="flex space-x-2">
            <input
              :value="csvFilePath"
              type="text"
              placeholder="Pilih file .csv / .csv.gz..."
              readonly
              @click="browseCsvFile"
              class="flex-1 bg-boba-950 border border-boba-700 rounded-lg px-3 py-1.5 text-xs text-slate-100 font-mono cursor-pointer"
            />
            <button
              type="button"
              :disabled="importBusy"
              @click="browseCsvFile"
              class="px-3 py-1.5 bg-boba-800 hover:bg-boba-700 disabled:opacity-50 text-slate-200 rounded-lg text-xs font-medium transition flex items-center space-x-1.5"
            >
              <Icon icon="lucide:folder-open" class="w-3.5 h-3.5 text-sky-400" />
              <span>Browse</span>
            </button>
          </div>
          <p v-if="csvPreview" class="text-[11px] text-slate-500">
            Ukuran file: {{ formatBytes(csvPreview.fileSize) }}{{ csvPreview.isGzip ? ' (gzip)' : '' }} - dibaca bertahap (streaming), aman untuk file besar.
          </p>
        </div>

        <div class="grid grid-cols-2 gap-3 bg-boba-950/70 p-3 rounded-xl border border-boba-800">
          <label class="space-y-1 text-[11px] text-slate-400">
            <span class="block font-semibold text-slate-300">Tabel Tujuan</span>
            <select
              v-model="targetTableName"
              :disabled="importBusy"
              class="w-full bg-boba-900 border border-boba-700 rounded px-2.5 py-1.5 text-xs text-sky-300 font-mono focus:outline-none"
            >
              <option value="">-- Pilih Tabel Tujuan --</option>
              <option v-for="tbl in tables" :key="tbl.name" :value="tbl.name">
                {{ tbl.name }}
              </option>
            </select>
          </label>

          <label class="space-y-1 text-[11px] text-slate-400">
            <span class="block font-semibold text-slate-300">Pemisah Kolom (Delimiter)</span>
            <select
              v-model="csvDelimiter"
              :disabled="importBusy"
              @change="refreshCsvPreview"
              class="w-full bg-boba-900 border border-boba-700 rounded px-2.5 py-1.5 text-xs text-slate-100 focus:outline-none"
            >
              <option value=",">Koma (,)</option>
              <option value=";">Titik koma (;)</option>
              <option value="&#9;">Tab (\t)</option>
              <option value="|">Pipe (|)</option>
            </select>
          </label>

          <label class="flex items-start space-x-2 text-[11px] text-slate-400">
            <input v-model="csvHasHeader" :disabled="importBusy" type="checkbox" class="mt-0.5" />
            <span>Baris pertama adalah nama kolom (header)</span>
          </label>

          <label class="flex items-start space-x-2 text-[11px] text-slate-400">
            <input v-model="csvEmptyAsNull" :disabled="importBusy" type="checkbox" class="mt-0.5" />
            <span>Field kosong / NULL tanpa kutip disimpan sebagai SQL NULL</span>
          </label>

          <label class="col-span-2 flex items-center justify-between text-[11px] text-slate-400 pt-1 border-t border-boba-800/70">
            <span class="font-semibold text-slate-300">Ukuran Batch CSV (baris per INSERT)</span>
            <select
              v-model.number="csvBatchRows"
              :disabled="importBusy || (bulkLoad && isPostgres)"
              class="bg-boba-900 border border-boba-700 rounded px-2 py-1 text-xs text-slate-100 focus:outline-none disabled:opacity-50"
            >
              <option :value="1000">1.000 baris</option>
              <option :value="2000">2.000 baris</option>
              <option :value="5000">5.000 baris</option>
              <option :value="10000">10.000 baris</option>
            </select>
          </label>
        </div>

        <div v-if="csvPreview && csvPreview.headers.length > 0" class="space-y-1.5">
          <div class="text-[11px] text-slate-400">
            Terdeteksi <strong class="text-emerald-400">{{ csvPreview.headers.length }} kolom</strong>
            <span v-if="csvPreview.sampleRows.length > 0"> (menampilkan {{ csvPreview.sampleRows.length }} contoh baris pertama):</span>
          </div>
          <div class="overflow-x-auto bg-black/50 border border-boba-800 rounded-lg max-h-40">
            <table class="w-full text-[11px] font-mono text-left border-collapse">
              <thead class="bg-boba-950 text-sky-300 sticky top-0">
                <tr>
                  <th
                    v-for="(col, cIdx) in csvPreview.headers"
                    :key="cIdx"
                    class="px-2 py-1 border-b border-boba-800 whitespace-nowrap"
                  >
                    {{ csvHasHeader ? col : `kolom_${cIdx + 1}` }}
                  </th>
                </tr>
              </thead>
              <tbody class="text-slate-300 divide-y divide-boba-900">
                <tr v-if="!csvHasHeader">
                  <td
                    v-for="(val, cIdx) in csvPreview.headers"
                    :key="cIdx"
                    class="px-2 py-1 whitespace-nowrap max-w-[180px] truncate"
                  >
                    {{ val }}
                  </td>
                </tr>
                <tr v-for="(row, rIdx) in csvPreview.sampleRows.slice(0, csvHasHeader ? 5 : 4)" :key="rIdx">
                  <td
                    v-for="(val, cIdx) in row"
                    :key="cIdx"
                    class="px-2 py-1 whitespace-nowrap max-w-[180px] truncate"
                  >
                    {{ val }}
                  </td>
                </tr>
              </tbody>
            </table>
          </div>
        </div>
      </div>

      <!-- Shared Options -->
      <div class="grid grid-cols-2 gap-3">
        <label class="space-y-1 text-[11px] text-slate-400">
          <span class="block font-semibold text-slate-300">
            Jika ada {{ importMode === 'csv' ? 'baris' : 'statement' }} error
          </span>
          <select
            v-model="onErrorMode"
            :disabled="importBusy"
            class="w-full bg-boba-950 border border-boba-700 rounded px-2 py-1.5 text-xs text-slate-100 focus:outline-none"
          >
            <option value="stop">Berhenti (bisa dilanjutkan)</option>
            <option value="skip">Lewati dan catat ke log</option>
          </select>
        </label>
        <label class="flex items-start space-x-2 text-[11px] text-slate-400 pt-5">
          <input v-model="disableFk" :disabled="importBusy" type="checkbox" class="mt-0.5" />
          <span>Matikan cek foreign key/unique selama import (lebih cepat)</span>
        </label>
        <label class="col-span-2 flex items-start space-x-2 text-[11px] text-slate-300 bg-boba-950/60 border border-boba-800 rounded-lg p-2.5 cursor-pointer">
          <input v-model="bulkLoad" :disabled="importBusy" type="checkbox" class="mt-0.5" />
          <div class="space-y-0.5 flex-1">
            <span class="font-semibold text-sky-300">Mode Bulk Load (lebih cepat untuk data besar)</span>
            <p class="text-[10px] text-slate-400 leading-relaxed">{{ bulkLoadHint }}</p>
            <div v-if="bulkLoad && canUseParallel" class="pt-1.5 flex items-center justify-between gap-2 border-t border-boba-800/60 mt-1.5" @click.stop>
              <span class="text-[10px] text-slate-300 font-medium">Koneksi Paralel (worker):</span>
              <select
                v-model.number="parallelWorkers"
                :disabled="importBusy"
                class="bg-boba-900 border border-boba-700 rounded px-2 py-0.5 text-[11px] text-slate-100 focus:outline-none disabled:opacity-50"
              >
                <option :value="1">1 koneksi (default)</option>
                <option :value="2">2 koneksi paralel</option>
                <option :value="3">3 koneksi paralel</option>
                <option :value="4">4 koneksi paralel</option>
              </select>
            </div>
          </div>
        </label>
      </div>

      <!-- Shared Live Progress Panel -->
      <div v-if="importProgress" class="space-y-2 bg-boba-950/70 p-3 rounded-xl border border-boba-800">
        <div class="flex items-center justify-between text-[11px]">
          <span class="font-semibold" :class="statusClass">{{ statusLabel }}</span>
          <span class="text-slate-400 font-mono">{{ importProgress.percent }}%</span>
        </div>
        <div class="h-2 bg-boba-900 rounded-full overflow-hidden">
          <div class="h-full bg-sky-500 transition-all duration-200" :style="{ width: `${importProgress.percent}%` }"></div>
        </div>
        <div class="grid grid-cols-2 gap-x-4 gap-y-1 text-[11px] font-mono text-slate-300">
          <span>Baris terpengaruh: <strong class="text-emerald-300">{{ importProgress.rowsAffected.toLocaleString('id-ID') }}</strong></span>
          <span>Kecepatan: <strong class="text-sky-300">{{ importProgress.rowsPerSec.toLocaleString('id-ID') }}</strong> baris/dtk</span>
          <span>
            {{ importMode === 'csv' ? 'Batch' : 'Statement' }}:
            {{ importProgress.statementsDone.toLocaleString('id-ID') }}
            <template v-if="importProgress.statementsFailed > 0">
              (<span class="text-amber-400">{{ importProgress.statementsFailed }} {{ importMode === 'csv' ? 'baris' : '' }} dilewati</span>)
            </template>
          </span>
          <span>Data: {{ formatBytes(importProgress.bytesRead) }} / {{ formatBytes(importProgress.totalBytes) }}</span>
          <span>Berjalan: {{ formatDuration(importProgress.elapsedMs) }}</span>
          <span>Sisa (perkiraan): {{ importEta }}</span>
        </div>
        <p v-if="importProgress.message" class="text-[11px] text-slate-400 break-words">{{ importProgress.message }}</p>
        <div v-if="importProgress.statementsFailed > 0 && importProgress.errorLogPath" class="flex items-center justify-between gap-2 text-[11px] text-amber-300/80">
          <span class="truncate" :title="importProgress.errorLogPath">
            Log error yang dilewati: {{ importProgress.errorLogPath }}
          </span>
          <button
            type="button"
            @click="logViewerStore.open({ filePath: importProgress.errorLogPath, title: 'Log Error Import', initialFilter: 'all' })"
            class="px-2 py-0.5 rounded bg-amber-950/80 hover:bg-amber-600 border border-amber-500/40 text-amber-200 hover:text-white text-[10px] font-sans font-medium transition shrink-0 flex items-center space-x-1"
          >
            <Icon icon="lucide:scroll-text" class="w-3 h-3" />
            <span>Lihat Log Error</span>
          </button>
        </div>
      </div>

      <!-- Status Result (when no live progress panel shown) -->
      <div
        v-if="importStatus && !importProgress"
        class="p-3 rounded-lg text-xs font-mono"
        :class="importStatus.success ? 'bg-emerald-950/60 border border-emerald-800 text-emerald-300' : 'bg-rose-950/60 border border-rose-800 text-rose-300'"
      >
        <div class="flex items-center space-x-2">
          <span>{{ importStatus.success ? '✅' : '⚠️' }}</span>
          <span>{{ importStatus.message }}</span>
        </div>
      </div>

      <!-- Actions Footer -->
      <div class="border-t border-boba-800 pt-3 flex items-center justify-end space-x-2">
        <template v-if="importBusy">
          <button
            type="button"
            @click="pauseImport"
            :disabled="importStopping"
            class="px-3 py-1.5 bg-amber-600/80 hover:bg-amber-500 disabled:opacity-50 text-white rounded-lg text-xs font-semibold transition"
          >
            Jeda
          </button>
          <button
            type="button"
            @click="cancelImport"
            :disabled="importStopping"
            class="px-3 py-1.5 bg-rose-600 hover:bg-rose-500 disabled:opacity-50 text-white rounded-lg text-xs font-semibold transition"
          >
            Batalkan Import
          </button>
        </template>
        <template v-else>
          <button
            type="button"
            @click="requestClose"
            class="px-3 py-1.5 bg-boba-800 hover:bg-boba-700 text-slate-300 rounded-lg text-xs transition"
          >
            Tutup
          </button>
          <button
            v-if="canResume"
            type="button"
            @click="startImport(true)"
            class="px-4 py-1.5 bg-emerald-600 hover:bg-emerald-500 text-white rounded-lg text-xs font-semibold shadow-md transition"
          >
            Lanjutkan
          </button>
          <button
            type="button"
            @click="startImport(false)"
            :disabled="!canStart"
            class="px-4 py-1.5 bg-sky-600 hover:bg-sky-500 disabled:opacity-50 text-white rounded-lg text-xs font-semibold shadow-md transition flex items-center space-x-1.5"
          >
            <span>{{ canResume ? 'Ulangi dari Awal' : 'Mulai Import' }}</span>
          </button>
        </template>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, watch, computed, onMounted, onBeforeUnmount } from 'vue';
import { Icon } from '@iconify/vue';
import { useDialogStore } from '../stores/dialogStore.js';
import { useLogViewerStore } from '../stores/logViewerStore.js';
import { tauriBridge } from '../services/tauriBridge.js';
import { formatDuration } from '../utils/formatDuration.js';
import type {
  DbConnectionConfig,
  DbTableMeta,
  DbImportProgressEvent,
  CsvImportPreview,
} from '../types/index.js';

const props = defineProps<{
  isOpen: boolean;
  dbConfig?: DbConnectionConfig | null;
  activeDb?: string;
  tables: DbTableMeta[];
  defaultTable?: string;
}>();

const emit = defineEmits(['close', 'imported']);

const dialogStore = useDialogStore();
const logViewerStore = useLogViewerStore();

const importMode = ref<'sql' | 'csv'>('sql');
const sqlFilePath = ref('');

const csvFilePath = ref('');
const csvPreview = ref<CsvImportPreview | null>(null);
const csvDelimiter = ref(',');
const csvHasHeader = ref(true);
const csvEmptyAsNull = ref(true);
const csvBatchRows = ref(5000);
const targetTableName = ref('');

const onErrorMode = ref<'stop' | 'skip'>('stop');
const disableFk = ref(true);
const bulkLoad = ref(true);
const parallelWorkers = ref(1);

const isPostgres = computed(() => {
  const e = (props.dbConfig?.engine || '').toLowerCase();
  return e === 'postgres' || e === 'postgresql';
});

const isSqlite = computed(() => (props.dbConfig?.engine || '').toLowerCase() === 'sqlite');

const canUseParallel = computed(() => {
  if (isSqlite.value) return false;
  if (isPostgres.value && importMode.value === 'csv') return false;
  return true;
});

const bulkLoadHint = computed(() => {
  const e = (props.dbConfig?.engine || '').toLowerCase();
  if (e === 'postgres' || e === 'postgresql') {
    return 'PostgreSQL CSV memakai native COPY FROM STDIN (16 MB / 100.000 baris per chunk; mode Lewati error: 4 MB / 25.000 baris dengan fallback SAVEPOINT per baris) + commit 64 MB untuk SQL. Di managed DB, matikan opsi Foreign Key bila user bukan superuser.';
  }
  if (e === 'sqlite') {
    return 'SQLite mengaktifkan PRAGMA synchronous=NORMAL, cache_size 64 MB, temp_store=MEMORY, dan transaksi commit 64 MB.';
  }
  return 'MySQL/MariaDB memakai batch dinamis sesuai @@max_allowed_packet (hingga 16 MB, hingga 10.000 baris/INSERT), skip SAVEPOINT di mode Berhenti, dan commit per 128 MB. (Driver sqlx saat ini belum mendukung protokol LOAD DATA LOCAL INFILE.)';
});

const importProgress = ref<DbImportProgressEvent | null>(null);
const activeImportId = ref('');
const importStarting = ref(false);
const importStopping = ref(false);
const resumeOffset = ref(0);
const canResume = ref(false);
const progressBase = ref({ rows: 0, stmts: 0, failed: 0, elapsed: 0 });
const importStatus = ref<{ success: boolean; message: string } | null>(null);
let unlistenImport: (() => void) | null = null;

const importBusy = computed(() => {
  if (importStarting.value) return true;
  const s = importProgress.value?.status;
  return s === 'running' || s === 'reconnecting';
});

const canStart = computed(() => {
  if (!props.dbConfig || importBusy.value) return false;
  if (importMode.value === 'sql') return Boolean(sqlFilePath.value);
  return Boolean(csvFilePath.value && targetTableName.value);
});

const activeFileSize = computed(() => importProgress.value?.totalBytes ?? 0);

const statusLabel = computed(() => {
  switch (importProgress.value?.status) {
    case 'running': return 'Sedang mengimpor...';
    case 'reconnecting': return 'Menyambung ulang...';
    case 'paused': return 'Dijeda';
    case 'cancelled': return 'Dibatalkan';
    case 'completed': return 'Selesai';
    case 'error': return 'Berhenti karena error';
    default: return '';
  }
});

const statusClass = computed(() => {
  switch (importProgress.value?.status) {
    case 'completed': return 'text-emerald-400';
    case 'error': return 'text-rose-400';
    case 'paused': case 'reconnecting': return 'text-amber-400';
    case 'cancelled': return 'text-slate-400';
    default: return 'text-sky-400';
  }
});

const importEta = computed(() => {
  const p = importProgress.value;
  if (!p || progressBase.value.elapsed > 0 || p.percent <= 0 || p.percent >= 100 || p.status !== 'running') {
    return '-';
  }
  return formatDuration((p.elapsedMs * (100 - p.percent)) / p.percent);
});

watch(
  () => props.isOpen,
  (open) => {
    if (open) {
      importStatus.value = null;
      if (!targetTableName.value) {
        targetTableName.value = props.defaultTable || (props.tables[0]?.name ?? '');
      }
    }
  }
);

function resetProgress() {
  importProgress.value = null;
  canResume.value = false;
  resumeOffset.value = 0;
  progressBase.value = { rows: 0, stmts: 0, failed: 0, elapsed: 0 };
  importStatus.value = null;
}

function switchMode(mode: 'sql' | 'csv') {
  if (importBusy.value || importMode.value === mode) return;
  importMode.value = mode;
  resetProgress();
}

function formatBytes(n: number): string {
  if (!n || n < 1024) return `${n || 0} B`;
  const units = ['KB', 'MB', 'GB', 'TB'];
  let v = n / 1024;
  let i = 0;
  while (v >= 1024 && i < units.length - 1) { v /= 1024; i++; }
  return `${v.toFixed(v >= 100 ? 0 : 1)} ${units[i]}`;
}

async function browseSqlFile() {
  if (importBusy.value) return;
  try {
    const selected = await tauriBridge.fsPickFiles(
      undefined,
      'Pilih File Script SQL (.tar.gz / .sql / .sql.gz)',
      [{ name: 'SQL & Arsip Tar Gzip', extensions: ['sql', 'gz', 'tgz'] }],
      false
    );
    const file = selected[0];
    if (file) {
      sqlFilePath.value = file;
      resetProgress();
    }
  } catch (err: any) {
    dialogStore.showToast(`Gagal membuka dialog file: ${err?.message || err}`, 'error', 3000);
  }
}

async function browseCsvFile() {
  if (importBusy.value) return;
  try {
    const selected = await tauriBridge.fsPickFiles(
      undefined,
      'Pilih File CSV',
      [{ name: 'CSV Data', extensions: ['csv', 'txt', 'gz'] }],
      false
    );
    const file = selected[0];
    if (file) {
      csvFilePath.value = file;
      resetProgress();
      await loadCsvPreview(file);
    }
  } catch (err: any) {
    dialogStore.showToast(`Gagal membuka dialog file: ${err?.message || err}`, 'error', 3000);
  }
}

async function loadCsvPreview(path: string, delimiter?: string) {
  try {
    const preview = await tauriBridge.dbmsImportPreviewCsv(path, delimiter);
    csvPreview.value = preview;
    csvDelimiter.value = preview.delimiter;
  } catch (err: any) {
    csvPreview.value = null;
    importStatus.value = { success: false, message: String(err?.message || err) };
  }
}

async function refreshCsvPreview() {
  if (!csvFilePath.value || importBusy.value) return;
  await loadCsvPreview(csvFilePath.value, csvDelimiter.value);
}

function handleImportEvent(evt: DbImportProgressEvent) {
  if (evt.importId !== activeImportId.value) return;
  importStarting.value = false;
  importProgress.value = {
    ...evt,
    rowsAffected: evt.rowsAffected + progressBase.value.rows,
    statementsDone: evt.statementsDone + progressBase.value.stmts,
    statementsFailed: evt.statementsFailed + progressBase.value.failed,
    elapsedMs: evt.elapsedMs + progressBase.value.elapsed,
  };
  if (evt.status === 'running' || evt.status === 'reconnecting') return;
  importStopping.value = false;
  resumeOffset.value = evt.resumeOffset;
  canResume.value = evt.canResume && (evt.status === 'paused' || evt.status === 'error');
  if (evt.status === 'completed') {
    importStatus.value = { success: true, message: evt.message };
    dialogStore.showToast(
      importMode.value === 'csv' ? 'Import CSV selesai!' : 'Import SQL selesai!',
      'success',
      2500
    );
    emit('imported');
  } else if (evt.status === 'error') {
    importStatus.value = { success: false, message: evt.message };
  }
}

async function startImport(resume: boolean) {
  if (!props.dbConfig || importBusy.value) return;
  const isCsv = importMode.value === 'csv';
  const filePath = isCsv ? csvFilePath.value : sqlFilePath.value;
  if (!filePath) return;
  if (isCsv && !targetTableName.value) {
    dialogStore.showToast('Pilih tabel tujuan terlebih dahulu.', 'warning', 2500);
    return;
  }

  if (!resume) {
    const label = isCsv
      ? `File CSV "${filePath}" akan diimpor ke tabel "${targetTableName.value}"`
      : `Script "${filePath}" akan dijalankan ke database`;
    const dbPart = props.activeDb ? ` "${props.activeDb}"` : '';
    const ok = await dialogStore.confirm({
      title: isCsv ? 'Mulai import CSV?' : 'Mulai import SQL?',
      description: `${label}${isCsv ? ` di database${dbPart}` : dbPart}. Pastikan file dan target sudah benar; data yang sudah di-commit tidak bisa dibatalkan.`,
      confirmText: 'Ya, mulai import',
      cancelText: 'Batal',
      isDestructive: false,
    });
    if (!ok) return;
    resumeOffset.value = 0;
    progressBase.value = { rows: 0, stmts: 0, failed: 0, elapsed: 0 };
  } else if (importProgress.value) {
    progressBase.value = {
      rows: importProgress.value.rowsAffected,
      stmts: importProgress.value.statementsDone,
      failed: importProgress.value.statementsFailed,
      elapsed: importProgress.value.elapsedMs,
    };
  }

  importStatus.value = null;
  canResume.value = false;
  importStopping.value = false;
  importStarting.value = true;
  activeImportId.value = `imp-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;

  try {
    await tauriBridge.dbmsImportStart(props.dbConfig, {
      importId: activeImportId.value,
      selectedDb: props.activeDb || undefined,
      filePath,
      startOffset: resume ? resumeOffset.value : 0,
      disableFkChecks: disableFk.value,
      onError: onErrorMode.value,
      mode: importMode.value,
      targetTable: isCsv ? targetTableName.value : undefined,
      csvDelimiter: isCsv ? csvDelimiter.value : undefined,
      csvHasHeader: isCsv ? csvHasHeader.value : undefined,
      csvBatchRows: isCsv ? csvBatchRows.value : undefined,
      csvEmptyAsNull: isCsv ? csvEmptyAsNull.value : undefined,
      bulkLoad: bulkLoad.value,
      parallelWorkers: bulkLoad.value && canUseParallel.value ? parallelWorkers.value : 1,
    });
  } catch (err: any) {
    importStarting.value = false;
    importStatus.value = { success: false, message: String(err?.message || err) };
  }
}

async function pauseImport() {
  importStopping.value = true;
  await tauriBridge.dbmsImportStop(activeImportId.value, false);
}

async function cancelImport() {
  const ok = await dialogStore.confirm({
    title: 'Batalkan import?',
    description:
      'Import akan dihentikan. Data yang sudah di-commit ke database tetap ada dan tidak otomatis dihapus. ' +
      'Gunakan Jeda jika ingin melanjutkan nanti.',
    confirmText: 'Ya, batalkan',
    cancelText: 'Lanjutkan import',
    isDestructive: true,
  });
  if (!ok) return;
  importStopping.value = true;
  await tauriBridge.dbmsImportStop(activeImportId.value, true);
}

function requestClose() {
  if (importBusy.value) {
    dialogStore.showToast('Jeda atau batalkan import terlebih dahulu sebelum menutup.', 'info', 2500);
    return;
  }
  emit('close');
}

onMounted(async () => {
  unlistenImport = await tauriBridge.onDbmsImportProgress(handleImportEvent);
});

onBeforeUnmount(() => {
  unlistenImport?.();
});
</script>
