<template>
  <div
    v-if="importStore.isTrayVisible && importStore.jobs.length > 0"
    :class="[
      'fixed right-4 z-[59] pointer-events-none select-none font-sans transition-all',
      dumpStore.isTrayVisible && dumpStore.jobs.length > 0
        ? (dumpStore.isMinimized ? 'bottom-16' : 'bottom-[380px]')
        : 'bottom-4'
    ]"
  >
    <!-- Mode Minimized -->
    <div
      v-if="importStore.isMinimized"
      @click="importStore.isMinimized = false"
      class="pointer-events-auto cursor-pointer bg-boba-900/95 hover:bg-boba-800 border border-emerald-500/40 shadow-2xl rounded-full px-3.5 py-2 flex items-center space-x-2.5 backdrop-blur-md transition group"
      title="Klik untuk membuka detail antrian Database Import"
    >
      <Icon
        v-if="importStore.hasRunningJobs"
        icon="lucide:loader-2"
        class="w-4 h-4 text-emerald-400 animate-spin shrink-0"
      />
      <Icon
        v-else-if="importStore.hasPausedJobs || hasErrorJob"
        icon="lucide:alert-circle"
        class="w-4 h-4 text-amber-400 shrink-0"
      />
      <Icon
        v-else
        icon="lucide:check-circle-2"
        class="w-4 h-4 text-emerald-400 shrink-0"
      />

      <div class="text-xs flex items-center space-x-2">
        <span class="font-semibold text-slate-100">
          {{
            importStore.hasActiveOrQueuedJobs
              ? `Import DB (${importStore.activeOrQueuedJobs.length})`
              : importStore.hasPausedJobs
              ? `Import Dijeda (${importStore.pausedJobs.length})`
              : `Import Selesai (${importStore.jobs.length})`
          }}
        </span>
        <template v-if="importStore.hasRunningJobs">
          <span class="font-mono font-bold text-emerald-300">{{ importStore.overallPercent }}%</span>
          <span
            v-if="importStore.totalRowsPerSec > 0"
            class="text-[11px] font-mono text-amber-300 hidden sm:inline"
          >
            • {{ formatNumber(importStore.totalRowsPerSec) }}/dtk
          </span>
        </template>
      </div>

      <Icon
        icon="lucide:chevron-up"
        class="w-3.5 h-3.5 text-slate-400 group-hover:text-white transition"
      />
    </div>

    <!-- Mode Expanded -->
    <div
      v-else
      class="pointer-events-auto w-[370px] max-w-[calc(100vw-2rem)] bg-boba-900/95 border border-boba-700 rounded-xl shadow-2xl backdrop-blur-md overflow-hidden flex flex-col"
    >
      <div class="px-3.5 py-2.5 bg-boba-950/90 border-b border-boba-800 flex items-center justify-between">
        <div class="flex items-center space-x-2 truncate">
          <Icon
            :icon="importStore.hasRunningJobs ? 'lucide:loader-2' : 'lucide:file-up'"
            :class="[
              'w-4 h-4 shrink-0',
              importStore.hasRunningJobs
                ? 'text-emerald-400 animate-spin'
                : hasErrorJob
                ? 'text-rose-400'
                : importStore.hasPausedJobs
                ? 'text-amber-400'
                : 'text-emerald-400'
            ]"
          />
          <span class="text-xs font-bold text-slate-100 truncate">
            Background Database Import
          </span>
        </div>

        <div class="flex items-center space-x-1 shrink-0">
          <button
            type="button"
            @click="openImportLogs"
            :class="[
              'px-1.5 py-0.5 rounded text-[10px] transition flex items-center space-x-1',
              hasErrorJob
                ? 'text-rose-300 bg-rose-950/70 hover:bg-rose-900 border border-rose-500/40'
                : 'text-slate-400 hover:text-sky-300 hover:bg-boba-800'
            ]"
            title="Lihat log error import"
          >
            <Icon icon="lucide:scroll-text" class="w-3 h-3" />
            <span>Log</span>
          </button>
          <button
            v-if="importStore.finishedJobs.length > 0"
            type="button"
            @click="importStore.clearFinishedJobs()"
            class="px-1.5 py-0.5 rounded text-[10px] text-slate-400 hover:text-slate-100 hover:bg-boba-800 transition"
          >
            Bersihkan
          </button>
          <button
            type="button"
            @click="importStore.isMinimized = true"
            class="w-6 h-6 rounded flex items-center justify-center text-slate-400 hover:text-slate-100 hover:bg-boba-800 transition"
            title="Perkecil ke pojok bawah"
          >
            <Icon icon="lucide:minus" class="w-3.5 h-3.5" />
          </button>
          <button
            v-if="!importStore.hasActiveOrQueuedJobs"
            type="button"
            @click="importStore.closeOrMinimizeTray()"
            class="w-6 h-6 rounded flex items-center justify-center text-slate-400 hover:text-slate-100 hover:bg-boba-800 transition"
            title="Tutup panel"
          >
            <Icon icon="lucide:x" class="w-3.5 h-3.5" />
          </button>
        </div>
      </div>

      <!-- Scope Filter (when viewing a DBMS tab) -->
      <div
        v-if="activeConnectionId"
        class="px-3 py-1.5 bg-boba-950/60 border-b border-boba-800/80 flex items-center justify-between gap-2 text-[10px]"
      >
        <span class="text-slate-400 truncate">
          Koneksi: <strong class="text-slate-200">{{ activeConnectionName }}</strong>
        </span>
        <div class="flex items-center space-x-1 bg-boba-900 p-0.5 rounded border border-boba-800 shrink-0">
          <button
            type="button"
            @click="scopeFilter = 'current'"
            :class="[
              'px-1.5 py-0.5 rounded font-medium transition',
              scopeFilter === 'current'
                ? 'bg-sky-600 text-white'
                : 'text-slate-400 hover:text-slate-200'
            ]"
          >
            Koneksi Ini ({{ currentConnJobsCount }})
          </button>
          <button
            type="button"
            @click="scopeFilter = 'all'"
            :class="[
              'px-1.5 py-0.5 rounded font-medium transition',
              scopeFilter === 'all'
                ? 'bg-sky-600 text-white'
                : 'text-slate-400 hover:text-slate-200'
            ]"
          >
            Semua ({{ importStore.jobs.length }})
          </button>
        </div>
      </div>

      <!-- Job List (Active/Pending first, Completed at bottom) -->
      <div class="max-h-72 overflow-y-auto divide-y divide-boba-800/80">
        <div
          v-if="sortedTrayJobs.length === 0"
          class="p-4 text-center text-[11px] text-slate-400 space-y-1.5"
        >
          <p>Tidak ada proses import untuk koneksi <strong class="text-slate-200">{{ activeConnectionName }}</strong>.</p>
          <button
            type="button"
            @click="scopeFilter = 'all'"
            class="text-[10px] text-sky-400 hover:text-sky-300 underline"
          >
            Tampilkan {{ importStore.jobs.length }} job dari koneksi lain
          </button>
        </div>
        <div
          v-for="job in sortedTrayJobs"
          :key="job.id"
          :class="[
            'p-3 space-y-2 hover:bg-boba-950/30 transition text-xs',
            job.status === 'completed' ? 'opacity-75' : ''
          ]"
        >
          <div class="flex items-start justify-between gap-2">
            <div class="min-w-0 flex-1">
              <div class="flex items-center space-x-1.5">
                <span class="px-1.5 py-0.2 rounded bg-emerald-950 border border-emerald-700/60 text-emerald-300 text-[9px] font-mono font-bold uppercase shrink-0">
                  {{ job.mode }}
                </span>
                <span class="font-mono font-bold text-slate-100 truncate" :title="job.filePath">
                  {{ job.fileName }}
                </span>
              </div>
              <div class="flex items-center space-x-1.5 mt-0.5 min-w-0">
                <span
                  class="px-1.5 py-0.2 rounded bg-boba-800 border border-boba-700 text-sky-300 text-[9px] font-mono truncate max-w-[165px] shrink-0"
                  :title="`${job.connectionName} / ${job.databaseName}`"
                >
                  {{ job.connectionName }} • {{ job.databaseName }}
                </span>
                <span class="text-[10px] text-slate-400 truncate" :title="job.message">
                  {{ job.message }}
                </span>
              </div>
            </div>

            <div class="flex items-center space-x-1 shrink-0">
              <button
                v-if="job.status === 'running' || job.status === 'reconnecting' || job.status === 'queued'"
                type="button"
                @click="importStore.pauseJob(job.id)"
                class="px-1.5 py-0.5 rounded bg-amber-950/80 hover:bg-amber-600 border border-amber-500/40 text-amber-200 hover:text-white text-[10px] transition"
              >
                Jeda
              </button>
              <button
                v-if="job.status === 'paused' || job.status === 'error' || (job.status === 'cancelled' && job.canResume)"
                type="button"
                @click="importStore.resumeJob(job.id)"
                class="px-1.5 py-0.5 rounded bg-emerald-600 hover:bg-emerald-500 text-white text-[10px] font-semibold transition"
              >
                {{ job.canResume && job.resumeOffset > 0 ? 'Lanjut' : 'Ulang' }}
              </button>
              <button
                v-if="job.status === 'running' || job.status === 'reconnecting' || job.status === 'queued' || job.status === 'paused'"
                type="button"
                @click="importStore.cancelJob(job.id)"
                class="px-1.5 py-0.5 rounded bg-rose-950/80 hover:bg-rose-600 border border-rose-500/40 text-rose-200 hover:text-white text-[10px] transition"
              >
                ✕
              </button>
              <button
                v-if="job.status === 'completed' || job.status === 'cancelled' || job.status === 'error'"
                type="button"
                @click="importStore.removeJob(job.id)"
                class="w-5 h-5 rounded flex items-center justify-center text-slate-500 hover:text-slate-200 hover:bg-boba-800 transition"
              >
                <Icon icon="lucide:x" class="w-3 h-3" />
              </button>
            </div>
          </div>

          <div class="w-full bg-boba-950 rounded-full h-1.5 overflow-hidden">
            <div
              :class="[
                'h-1.5 transition-all duration-150',
                job.status === 'completed'
                  ? 'bg-emerald-500'
                  : job.status === 'reconnecting'
                  ? 'bg-amber-500'
                  : job.status === 'paused'
                  ? 'bg-indigo-400'
                  : job.status === 'error'
                  ? 'bg-rose-500'
                  : job.status === 'cancelled' || job.status === 'queued'
                  ? 'bg-slate-600'
                  : 'bg-gradient-to-r from-sky-500 to-emerald-400'
              ]"
              :style="{ width: `${job.status === 'completed' ? 100 : job.percent}%` }"
            ></div>
          </div>

          <div class="flex items-center justify-between gap-2 text-[10px] font-mono text-slate-400">
            <span class="truncate">
              <strong class="text-emerald-300">{{ formatNumber(job.rowsAffected) }}</strong> baris
              <span v-if="job.status === 'queued'" class="text-slate-500"> • antri</span>
            </span>
            <span class="shrink-0">
              <strong v-if="job.status === 'running' && job.rowsPerSec > 0" class="text-amber-300">
                {{ formatNumber(job.rowsPerSec) }}/dtk •
              </strong>
              <span>{{ formatBytes(job.bytesRead) }}</span>
              <span v-if="job.elapsedMs > 0"> • {{ formatDuration(job.elapsedMs) }}</span>
            </span>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, onMounted } from 'vue';
import { Icon } from '@iconify/vue';
import { useDbImportQueueStore } from '../stores/dbImportQueueStore.js';
import { useDbDumpQueueStore } from '../stores/dbDumpQueueStore.js';
import { useLogViewerStore } from '../stores/logViewerStore.js';
import { useSessionStore } from '../stores/sessionStore.js';
import { formatDuration } from '../utils/formatDuration.js';

const importStore = useDbImportQueueStore();
const dumpStore = useDbDumpQueueStore();
const logViewerStore = useLogViewerStore();
const sessionStore = useSessionStore();

const scopeFilter = ref<'all' | 'current'>('all');

const activeConnectionId = computed(() => {
  const tab = sessionStore.activeTab;
  if (tab?.type !== 'dbms' || !tab.dbConnection?.id) return '';
  return tab.dbConnection.id;
});

const activeConnectionName = computed(() => {
  const tab = sessionStore.activeTab;
  if (tab?.type !== 'dbms' || !tab.dbConnection) return '';
  return tab.dbConnection.name || tab.dbConnection.host || tab.dbConnection.id;
});

const activeConnPrefix = computed(() => {
  if (!activeConnectionId.value) return '';
  const safeId = activeConnectionId.value.replace(/[^a-zA-Z0-9_-]/g, '_');
  return `${safeId}_`;
});

const currentConnJobsCount = computed(() => {
  if (!activeConnPrefix.value) return 0;
  return importStore.jobs.filter(j => j.windowKey.startsWith(activeConnPrefix.value)).length;
});

const hasErrorJob = computed(() =>
  importStore.jobs.some(j => j.status === 'error' || j.statementsFailed > 0)
);

function traySortRank(status: string): number {
  switch (status) {
    case 'running':
      return 0;
    case 'reconnecting':
      return 1;
    case 'paused':
      return 2;
    case 'error':
      return 3;
    case 'queued':
      return 4;
    case 'cancelled':
      return 5;
    case 'completed':
      return 6;
    default:
      return 7;
  }
}

const sortedTrayJobs = computed(() => {
  const base =
    scopeFilter.value === 'current' && activeConnPrefix.value
      ? importStore.jobs.filter(j => j.windowKey.startsWith(activeConnPrefix.value))
      : importStore.jobs;
  return [...base].sort((a, b) => traySortRank(a.status) - traySortRank(b.status));
});

function openImportLogs() {
  logViewerStore.open({
    initialFilter: hasErrorJob.value ? 'error' : 'import',
    title: hasErrorJob.value ? 'Log Error Database Import' : 'Log Aktivitas Database Import',
  });
}

onMounted(() => {
  void importStore.ensureListener();
});

function formatNumber(n: number): string {
  return Number(n || 0).toLocaleString('id-ID');
}

function formatBytes(bytes: number): string {
  if (!bytes || bytes <= 0) return '0 B';
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}
</script>
