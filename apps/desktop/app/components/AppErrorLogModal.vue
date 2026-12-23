<template>
  <div
    v-if="logStore.isOpen"
    class="fixed inset-0 bg-boba-950/80 backdrop-blur-sm z-[90] flex items-center justify-center p-4 select-none animate-in fade-in duration-150"
    @click.self="logStore.close()"
  >
    <div class="bg-boba-900 border border-boba-700 rounded-xl max-w-4xl w-full h-[80vh] max-h-[760px] p-4 shadow-2xl flex flex-col space-y-3 font-sans">
      <!-- Header -->
      <div class="flex items-center justify-between border-b border-boba-800 pb-2.5 shrink-0">
        <div class="flex items-center space-x-2.5 min-w-0">
          <div class="w-8 h-8 rounded-lg bg-rose-500/10 border border-rose-500/30 flex items-center justify-center text-rose-400 shrink-0">
            <Icon icon="lucide:scroll-text" class="w-4 h-4" />
          </div>
          <div class="min-w-0">
            <h3 class="text-sm font-bold text-slate-100 truncate">{{ logStore.title }}</h3>
            <p class="text-[11px] font-mono text-slate-400 truncate" :title="logPath">
              {{ logPath || '%APPDATA%\\boba\\boba.log' }}
              <span v-if="exists && totalBytes > 0" class="text-slate-500">
                • {{ formatBytes(totalBytes) }}{{ truncated ? ' (menampilkan bagian terbaru)' : '' }}
              </span>
            </p>
          </div>
        </div>
        <button
          type="button"
          @click="logStore.close()"
          class="w-7 h-7 flex items-center justify-center rounded-lg text-slate-400 hover:text-slate-100 hover:bg-boba-800 transition text-sm shrink-0"
          title="Tutup viewer log"
        >
          ✕
        </button>
      </div>

      <!-- Toolbar: Filters, Search & Refresh -->
      <div class="flex flex-wrap items-center justify-between gap-2 shrink-0 text-xs">
        <div class="flex items-center space-x-1 bg-boba-950 p-1 rounded-lg border border-boba-800">
          <button
            v-for="item in filterOptions"
            :key="item.value"
            type="button"
            @click="activeFilter = item.value"
            :class="[
              'px-2 py-1 rounded text-[11px] font-medium transition flex items-center space-x-1',
              activeFilter === item.value
                ? item.activeClass
                : 'text-slate-400 hover:text-slate-200 hover:bg-boba-900'
            ]"
          >
            <span>{{ item.label }}</span>
            <span
              v-if="item.count > 0"
              class="px-1 rounded text-[10px] font-mono bg-black/30"
            >
              {{ item.count }}
            </span>
          </button>
        </div>

        <div class="flex items-center space-x-2 flex-1 min-w-[200px] max-w-sm">
          <div class="relative flex-1">
            <Icon icon="lucide:search" class="w-3.5 h-3.5 text-slate-500 absolute left-2.5 top-2 pointer-events-none" />
            <input
              v-model="searchQuery"
              type="text"
              placeholder="Cari teks di log..."
              class="w-full bg-boba-950 border border-boba-800 focus:border-sky-500 rounded-lg pl-8 pr-2.5 py-1 text-[11px] text-slate-200 placeholder-slate-500 focus:outline-none font-mono"
            />
          </div>
          <label class="flex items-center space-x-1 text-[11px] text-slate-400 cursor-pointer hover:text-slate-200 shrink-0" title="Muat ulang otomatis setiap 3 detik">
            <input
              v-model="autoRefresh"
              type="checkbox"
              class="rounded border-boba-700 bg-boba-900 text-sky-500 focus:ring-0"
            />
            <span>Auto</span>
          </label>
          <button
            type="button"
            @click="loadLogs"
            :disabled="loading"
            class="px-2.5 py-1 bg-boba-800 hover:bg-boba-700 border border-boba-700 text-slate-200 rounded-lg text-[11px] flex items-center space-x-1 transition shrink-0 disabled:opacity-50"
            title="Muat ulang log"
          >
            <Icon icon="lucide:refresh-cw" :class="['w-3 h-3 text-sky-400', loading ? 'animate-spin' : '']" />
            <span>Muat Ulang</span>
          </button>
        </div>
      </div>

      <!-- Log Output Panel -->
      <div
        ref="logContainerRef"
        class="flex-1 min-h-0 overflow-auto bg-boba-950 border border-boba-800 rounded-lg p-3 font-mono text-[11px] leading-relaxed select-text"
      >
        <div v-if="loadError" class="h-full flex flex-col items-center justify-center text-rose-400 space-y-2">
          <Icon icon="lucide:alert-triangle" class="w-6 h-6" />
          <p class="text-center font-sans text-xs">{{ loadError }}</p>
        </div>
        <div v-else-if="!exists" class="h-full flex flex-col items-center justify-center text-slate-500 space-y-2">
          <Icon icon="lucide:file-text" class="w-6 h-6 text-slate-600" />
          <p class="font-sans text-xs">File log belum dibuat — belum ada aktivitas atau error yang tercatat.</p>
        </div>
        <div v-else-if="filteredLines.length === 0" class="h-full flex flex-col items-center justify-center text-slate-500 space-y-1.5">
          <Icon icon="lucide:filter-x" class="w-5 h-5 text-slate-600" />
          <p class="font-sans text-xs">Tidak ada baris log yang cocok dengan filter saat ini.</p>
        </div>
        <div v-else class="space-y-0.5">
          <div
            v-for="(line, idx) in filteredLines"
            :key="idx"
            :class="['whitespace-pre-wrap break-all px-1.5 py-0.5 rounded', lineClass(line)]"
          >
            {{ line }}
          </div>
        </div>
      </div>

      <!-- Footer -->
      <div class="flex items-center justify-between border-t border-boba-800 pt-2.5 shrink-0 text-xs">
        <div class="text-[11px] text-slate-400 font-mono">
          {{ filteredLines.length.toLocaleString('id-ID') }} / {{ allLines.length.toLocaleString('id-ID') }} baris ditampilkan
        </div>
        <div class="flex items-center space-x-2">
          <button
            type="button"
            @click="clearLogs"
            :disabled="!exists || clearing"
            class="px-3 py-1.5 bg-rose-950/70 hover:bg-rose-600 border border-rose-500/40 text-rose-200 hover:text-white rounded-lg text-[11px] font-medium flex items-center space-x-1.5 transition disabled:opacity-40"
            :title="logStore.filePath ? 'Hapus file log error import ini' : 'Hapus boba.log dan backup boba.log.1'"
          >
            <Icon :icon="clearing ? 'lucide:loader-2' : 'lucide:trash-2'" :class="['w-3.5 h-3.5', clearing ? 'animate-spin' : '']" />
            <span>{{ clearing ? 'Menghapus...' : 'Hapus Log' }}</span>
          </button>
          <button
            type="button"
            @click="copyLogs"
            :disabled="filteredLines.length === 0"
            class="px-3 py-1.5 bg-boba-800 hover:bg-boba-700 border border-boba-700 text-slate-200 rounded-lg text-[11px] font-medium flex items-center space-x-1.5 transition disabled:opacity-40"
          >
            <Icon icon="lucide:copy" class="w-3.5 h-3.5 text-sky-400" />
            <span>Salin</span>
          </button>
          <button
            type="button"
            @click="openExternal"
            class="px-3 py-1.5 bg-boba-800 hover:bg-boba-700 border border-boba-700 text-slate-200 rounded-lg text-[11px] font-medium flex items-center space-x-1.5 transition"
            :title="logStore.filePath ? 'Tampilkan file log di File Explorer' : 'Buka boba.log di Notepad'"
          >
            <Icon :icon="logStore.filePath ? 'lucide:folder-open' : 'lucide:external-link'" class="w-3.5 h-3.5 text-slate-300" />
            <span>{{ logStore.filePath ? 'Tampilkan File' : 'Buka di Notepad' }}</span>
          </button>
          <button
            type="button"
            @click="logStore.close()"
            class="px-4 py-1.5 bg-sky-600 hover:bg-sky-500 text-white rounded-lg text-[11px] font-semibold transition"
          >
            Tutup
          </button>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, watch, nextTick, onBeforeUnmount } from 'vue';
import { Icon } from '@iconify/vue';
import { useLogViewerStore, type LogViewerFilter } from '../stores/logViewerStore.js';
import { useDialogStore } from '../stores/dialogStore.js';
import { tauriBridge } from '../services/tauriBridge.js';

const logStore = useLogViewerStore();
const dialogStore = useDialogStore();

const loading = ref(false);
const clearing = ref(false);
const loadError = ref('');
const logPath = ref('');
const rawContent = ref('');
const totalBytes = ref(0);
const truncated = ref(false);
const exists = ref(true);

const activeFilter = ref<LogViewerFilter>('all');
const searchQuery = ref('');
const autoRefresh = ref(false);
const logContainerRef = ref<HTMLElement | null>(null);

let refreshTimer: ReturnType<typeof setInterval> | null = null;

const ERROR_REGEX = /error|gagal|timeout|terputus|warn|panic|membatalkan|interrupted|exception|failed/i;
const DUMP_REGEX = /\[dbms_dump\]/i;
const IMPORT_REGEX = /\[dbms_import\]|import-errors/i;

const allLines = computed(() => {
  if (!rawContent.value) return [];
  return rawContent.value.replace(/\r\n/g, '\n').split('\n').filter(l => l.length > 0);
});

const errorCount = computed(() => allLines.value.filter(l => ERROR_REGEX.test(l)).length);
const dumpCount = computed(() => allLines.value.filter(l => DUMP_REGEX.test(l)).length);
const importCount = computed(() => allLines.value.filter(l => IMPORT_REGEX.test(l)).length);

const filterOptions = computed(() => [
  {
    value: 'all' as LogViewerFilter,
    label: 'Semua',
    count: allLines.value.length,
    activeClass: 'bg-sky-600 text-white',
  },
  {
    value: 'error' as LogViewerFilter,
    label: 'Error / Warn',
    count: errorCount.value,
    activeClass: 'bg-rose-600 text-white',
  },
  {
    value: 'dump' as LogViewerFilter,
    label: 'Dump',
    count: dumpCount.value,
    activeClass: 'bg-indigo-600 text-white',
  },
  {
    value: 'import' as LogViewerFilter,
    label: 'Import',
    count: importCount.value,
    activeClass: 'bg-emerald-600 text-white',
  },
]);

const filteredLines = computed(() => {
  const q = searchQuery.value.trim().toLowerCase();
  return allLines.value.filter(line => {
    if (activeFilter.value === 'error' && !ERROR_REGEX.test(line)) return false;
    if (activeFilter.value === 'dump' && !DUMP_REGEX.test(line)) return false;
    if (activeFilter.value === 'import' && !IMPORT_REGEX.test(line)) return false;
    if (q && !line.toLowerCase().includes(q)) return false;
    return true;
  });
});

function lineClass(line: string): string {
  if (/error|gagal|panic|interrupted|exception|failed/i.test(line)) {
    return 'text-rose-300 bg-rose-950/30';
  }
  if (/timeout|terputus|warn|membatalkan|retry|reconnect/i.test(line)) {
    return 'text-amber-300 bg-amber-950/20';
  }
  if (DUMP_REGEX.test(line)) {
    return 'text-sky-200';
  }
  return 'text-slate-300';
}

function formatBytes(bytes: number): string {
  if (!bytes || bytes <= 0) return '0 B';
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

async function scrollToBottom() {
  await nextTick();
  if (logContainerRef.value) {
    logContainerRef.value.scrollTop = logContainerRef.value.scrollHeight;
  }
}

async function loadLogs() {
  loading.value = true;
  loadError.value = '';
  try {
    const res = await tauriBridge.readLogFileTail(logStore.filePath, 300 * 1024);
    logPath.value = res.path;
    rawContent.value = res.content;
    totalBytes.value = res.totalBytes;
    truncated.value = res.truncated;
    exists.value = res.exists;
    await scrollToBottom();
  } catch (err: any) {
    loadError.value = `Gagal membaca log: ${err?.message || err}`;
  } finally {
    loading.value = false;
  }
}

async function clearLogs() {
  if (clearing.value || !exists.value) return;
  const isImportLog = Boolean(logStore.filePath);
  const ok = await dialogStore.confirm({
    title: isImportLog ? 'Hapus file log error import?' : 'Hapus semua log aplikasi?',
    description: isImportLog
      ? 'File log error import ini akan dihapus permanen dari disk.'
      : 'File boba.log dan backup boba.log.1 akan dihapus permanen dari disk.',
    confirmText: 'Ya, hapus',
    cancelText: 'Batal',
    isDestructive: true,
  });
  if (!ok) return;

  clearing.value = true;
  try {
    await tauriBridge.clearLogFile(logStore.filePath);
    dialogStore.showToast(
      isImportLog ? 'Log error import berhasil dihapus' : 'Log aplikasi berhasil dihapus',
      'success',
      2500
    );
    await loadLogs();
  } catch (err: any) {
    dialogStore.showToast(`Gagal menghapus log: ${err?.message || err}`, 'error', 3500);
  } finally {
    clearing.value = false;
  }
}

async function copyLogs() {
  try {
    await navigator.clipboard.writeText(filteredLines.value.join('\n'));
    dialogStore.showToast(`${filteredLines.value.length} baris log disalin ke clipboard`, 'success', 2000);
  } catch (err: any) {
    dialogStore.showToast(`Gagal menyalin log: ${err?.message || err}`, 'error', 2500);
  }
}

async function openExternal() {
  try {
    if (logStore.filePath) {
      await tauriBridge.fsRevealInExplorer(logStore.filePath);
    } else {
      await tauriBridge.openLogFile();
    }
  } catch (err: any) {
    dialogStore.showToast(`Gagal membuka file log: ${err?.message || err}`, 'error', 2500);
  }
}

function stopTimer() {
  if (refreshTimer) {
    clearInterval(refreshTimer);
    refreshTimer = null;
  }
}

watch(
  () => logStore.isOpen,
  (open) => {
    if (open) {
      activeFilter.value = logStore.initialFilter;
      searchQuery.value = '';
      void loadLogs();
      if (autoRefresh.value) {
        stopTimer();
        refreshTimer = setInterval(() => void loadLogs(), 3000);
      }
    } else {
      stopTimer();
    }
  }
);

watch(autoRefresh, (enabled) => {
  stopTimer();
  if (enabled && logStore.isOpen) {
    refreshTimer = setInterval(() => void loadLogs(), 3000);
  }
});

onBeforeUnmount(() => {
  stopTimer();
});
</script>
