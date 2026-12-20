<template>
  <div
    v-if="dumpStore.isTrayVisible && dumpStore.jobs.length > 0"
    class="fixed bottom-4 right-4 z-[60] pointer-events-none select-none font-sans"
  >
    <!-- Mode Minimized (Compact Floating Pill) -->
    <div
      v-if="dumpStore.isMinimized"
      @click="dumpStore.isMinimized = false"
      class="pointer-events-auto cursor-pointer bg-boba-900/95 hover:bg-boba-800 border border-sky-500/40 shadow-2xl rounded-full px-3.5 py-2 flex items-center space-x-2.5 backdrop-blur-md transition group"
      title="Klik untuk membuka detail proses Database Dump"
    >
      <Icon
        v-if="dumpStore.hasRunningJobs"
        icon="lucide:loader-2"
        class="w-4 h-4 text-sky-400 animate-spin shrink-0"
      />
      <Icon
        v-else-if="dumpStore.hasResumableJobs"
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
            dumpStore.hasRunningJobs
              ? `Dump DB (${dumpStore.runningJobs.length})`
              : dumpStore.hasResumableJobs
              ? `Dump Tertunda (${dumpStore.resumableJobs.length})`
              : `Dump Selesai (${dumpStore.jobs.length})`
          }}
        </span>
        <template v-if="dumpStore.hasRunningJobs">
          <span class="font-mono font-bold text-sky-300">{{ dumpStore.overallPercent }}%</span>
          <span
            v-if="dumpStore.totalRowsPerSec > 0"
            class="text-[11px] font-mono text-amber-300 hidden sm:inline"
          >
            • {{ formatNumber(dumpStore.totalRowsPerSec) }}/dtk
          </span>
        </template>
      </div>

      <Icon
        icon="lucide:chevron-up"
        class="w-3.5 h-3.5 text-slate-400 group-hover:text-white transition"
      />
    </div>

    <!-- Mode Expanded (Floating Non-Blocking Background Tray) -->
    <div
      v-else
      class="pointer-events-auto w-[370px] max-w-[calc(100vw-2rem)] bg-boba-900/95 border border-boba-700 rounded-xl shadow-2xl backdrop-blur-md overflow-hidden flex flex-col"
    >
      <!-- Tray Header -->
      <div class="px-3.5 py-2.5 bg-boba-950/90 border-b border-boba-800 flex items-center justify-between">
        <div class="flex items-center space-x-2 truncate">
          <Icon
            :icon="dumpStore.hasRunningJobs ? 'lucide:loader-2' : 'lucide:database-backup'"
            :class="[
              'w-4 h-4 shrink-0',
              dumpStore.hasRunningJobs
                ? 'text-sky-400 animate-spin'
                : dumpStore.hasResumableJobs
                ? 'text-amber-400'
                : 'text-emerald-400'
            ]"
          />
          <span class="text-xs font-bold text-slate-100 truncate">
            Background Database Dump
          </span>
        </div>

        <div class="flex items-center space-x-1 shrink-0">
          <button
            type="button"
            @click="openDumpLogs"
            :class="[
              'px-1.5 py-0.5 rounded text-[10px] transition flex items-center space-x-1',
              hasProblemJob
                ? 'text-rose-300 bg-rose-950/70 hover:bg-rose-900 border border-rose-500/40'
                : 'text-slate-400 hover:text-sky-300 hover:bg-boba-800'
            ]"
            title="Lihat log error & aktivitas dump di dalam BOBA"
          >
            <Icon icon="lucide:scroll-text" class="w-3 h-3" />
            <span>Log</span>
          </button>
          <button
            v-if="dumpStore.finishedJobs.length > 0"
            type="button"
            @click="dumpStore.clearFinishedJobs()"
            class="px-1.5 py-0.5 rounded text-[10px] text-slate-400 hover:text-slate-100 hover:bg-boba-800 transition"
          >
            Bersihkan
          </button>
          <button
            type="button"
            @click="dumpStore.isMinimized = true"
            class="w-6 h-6 rounded flex items-center justify-center text-slate-400 hover:text-slate-100 hover:bg-boba-800 transition"
            title="Perkecil ke pojok bawah"
          >
            <Icon icon="lucide:minus" class="w-3.5 h-3.5" />
          </button>
          <button
            v-if="!dumpStore.hasRunningJobs"
            type="button"
            @click="dumpStore.closeOrMinimizeTray()"
            class="w-6 h-6 rounded flex items-center justify-center text-slate-400 hover:text-slate-100 hover:bg-boba-800 transition"
            title="Tutup panel"
          >
            <Icon icon="lucide:x" class="w-3.5 h-3.5" />
          </button>
        </div>
      </div>

      <!-- Job List -->
      <div class="max-h-72 overflow-y-auto divide-y divide-boba-800/80">
        <div
          v-for="job in dumpStore.jobs"
          :key="job.id"
          class="p-3 space-y-2 hover:bg-boba-950/30 transition text-xs"
        >
          <!-- Top Row: DB Identity & Actions -->
          <div class="flex items-start justify-between gap-2">
            <div class="min-w-0 flex-1">
              <div class="flex items-center space-x-1.5">
                <span class="px-1.5 py-0.2 rounded bg-sky-950 border border-sky-700/60 text-sky-300 text-[9px] font-mono font-bold uppercase shrink-0">
                  {{ job.engine }}
                </span>
                <span class="font-mono font-bold text-slate-100 truncate">
                  {{ job.databaseName }}
                </span>
              </div>
              <div class="text-[10px] text-slate-400 truncate mt-0.5" :title="job.message">
                {{ job.message }}
              </div>
            </div>

            <!-- Action Buttons -->
            <div class="flex items-center space-x-1 shrink-0">
              <button
                v-if="job.status === 'running' || job.status === 'reconnecting'"
                type="button"
                @click="dumpStore.pauseJob(job.id)"
                class="px-2 py-1 rounded bg-amber-950/80 hover:bg-amber-600 border border-amber-500/40 text-amber-200 hover:text-white text-[10px] font-medium transition"
                title="Jeda & simpan checkpoint"
              >
                Jeda
              </button>

              <button
                v-if="(job.status === 'paused' || job.status === 'interrupted') && job.canResume"
                type="button"
                @click="dumpStore.resumeJob(job.id)"
                class="px-2 py-1 rounded bg-emerald-600 hover:bg-emerald-500 text-white text-[10px] font-semibold transition flex items-center space-x-1"
                title="Lanjutkan dari checkpoint tanpa ulang dari 0"
              >
                <Icon icon="lucide:play" class="w-2.5 h-2.5" />
                <span>Lanjutkan</span>
              </button>

              <button
                v-if="job.status === 'running' || job.status === 'reconnecting' || job.status === 'paused' || job.status === 'interrupted'"
                type="button"
                @click="dumpStore.cancelJob(job.id)"
                class="px-1.5 py-1 rounded bg-rose-950/80 hover:bg-rose-600 border border-rose-500/40 text-rose-200 hover:text-white text-[10px] transition"
                title="Batalkan dump"
              >
                ✕
              </button>

              <button
                v-if="job.status === 'completed' && job.outputPath"
                type="button"
                @click="dumpStore.revealJobOutput(job.id)"
                class="px-2 py-1 rounded bg-emerald-950/70 hover:bg-emerald-600 border border-emerald-500/40 text-emerald-300 hover:text-white text-[10px] font-medium transition flex items-center space-x-1"
              >
                <Icon icon="lucide:folder-open" class="w-3 h-3" />
                <span>Buka</span>
              </button>

              <button
                v-if="job.status === 'error' || job.status === 'interrupted'"
                type="button"
                @click="logViewerStore.open({ initialFilter: 'error', title: 'Log Error Database Dump' })"
                class="px-1.5 py-1 rounded bg-rose-950/80 hover:bg-rose-600 border border-rose-500/40 text-rose-200 hover:text-white text-[10px] transition flex items-center space-x-1"
                title="Lihat detail error di boba.log"
              >
                <Icon icon="lucide:scroll-text" class="w-2.5 h-2.5" />
                <span>Log</span>
              </button>

              <button
                v-if="job.status === 'completed' || job.status === 'cancelled' || job.status === 'error'"
                type="button"
                @click="dumpStore.removeJob(job.id, false)"
                class="w-5 h-5 rounded flex items-center justify-center text-slate-500 hover:text-slate-200 hover:bg-boba-800 transition"
              >
                <Icon icon="lucide:x" class="w-3 h-3" />
              </button>
            </div>
          </div>

          <!-- Progress Bar -->
          <div class="w-full bg-boba-950 rounded-full h-1.5 overflow-hidden">
            <div
              :class="[
                'h-1.5 transition-all duration-150',
                job.status === 'completed'
                  ? 'bg-emerald-500'
                  : job.status === 'reconnecting' || job.status === 'interrupted'
                  ? 'bg-amber-500'
                  : job.status === 'paused'
                  ? 'bg-indigo-400'
                  : job.status === 'error'
                  ? 'bg-rose-500'
                  : job.status === 'cancelled'
                  ? 'bg-slate-600'
                  : 'bg-gradient-to-r from-sky-500 to-emerald-400',
                isIndeterminate(job) ? 'animate-pulse opacity-60' : ''
              ]"
              :style="{ width: `${job.status === 'completed' || isIndeterminate(job) ? 100 : job.percent}%` }"
            ></div>
          </div>

          <!-- Metrics Footer -->
          <div class="flex items-center justify-between gap-2 text-[10px] font-mono text-slate-400">
            <span
              class="truncate"
              :title="job.estimatedTotalRows > 0 ? `Estimasi total: ~${formatNumber(job.estimatedTotalRows)} baris` : undefined"
            >
              <strong class="text-slate-200">{{ job.completedTables }}/{{ job.totalTables }}</strong> tabel
              • <strong class="text-emerald-300">{{ formatNumber(job.dumpedRows) }}</strong> baris
            </span>
            <span class="shrink-0">
              <strong v-if="job.status === 'running' && job.rowsPerSec > 0" class="text-amber-300">
                {{ formatNumber(job.rowsPerSec) }}/dtk •
              </strong>
              <span>{{ formatBytes(job.bytesWritten) }}</span>
              <span v-if="job.elapsedMs > 0"> • {{ formatDuration(job.elapsedMs) }}</span>
            </span>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted } from 'vue';
import { Icon } from '@iconify/vue';
import { useDbDumpQueueStore } from '../stores/dbDumpQueueStore.js';
import { useLogViewerStore } from '../stores/logViewerStore.js';
import { formatDuration } from '../utils/formatDuration.js';
import type { DbDumpJobInfo } from '../types/index.js';

const dumpStore = useDbDumpQueueStore();
const logViewerStore = useLogViewerStore();

function isIndeterminate(job: DbDumpJobInfo): boolean {
  return (
    job.status === 'running' &&
    job.percent === 0 &&
    job.estimatedTotalRows === 0 &&
    job.completedTables === 0 &&
    job.dumpedRows > 0
  );
}

const hasProblemJob = computed(() =>
  dumpStore.jobs.some(j => j.status === 'error' || j.status === 'interrupted')
);

function openDumpLogs() {
  logViewerStore.open({
    initialFilter: hasProblemJob.value ? 'error' : 'dump',
    title: hasProblemJob.value ? 'Log Error Database Dump' : 'Log Aktivitas Database Dump',
  });
}

onMounted(() => {
  void dumpStore.ensureListener();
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
