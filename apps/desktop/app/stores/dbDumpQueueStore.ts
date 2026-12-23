import { defineStore } from 'pinia';
import { ref, computed } from 'vue';
import { tauriBridge } from '../services/tauriBridge.js';
import { useDialogStore } from './dialogStore.js';
import type {
  DbConnectionConfig,
  DbDumpRequest,
  DbDumpProgressEvent,
  DbDumpJobInfo,
} from '../types/index.js';

export const useDbDumpQueueStore = defineStore('dbDumpQueue', () => {
  const dialogStore = useDialogStore();

  const jobs = ref<DbDumpJobInfo[]>([]);
  const isTrayVisible = ref(false);
  const isMinimized = ref(false);

  let listenerInitialized = false;
  let pendingRefresh: Promise<void> | null = null;
  const TERMINAL_STATUSES = new Set(['completed', 'cancelled', 'error']);

  const runningJobs = computed(() =>
    jobs.value.filter(j => j.status === 'running' || j.status === 'reconnecting')
  );
  const resumableJobs = computed(() =>
    jobs.value.filter(j => j.status === 'paused' || j.status === 'interrupted')
  );
  const finishedJobs = computed(() =>
    jobs.value.filter(
      j => j.status === 'completed' || j.status === 'cancelled' || j.status === 'error'
    )
  );
  const hasRunningJobs = computed(() => runningJobs.value.length > 0);
  const hasResumableJobs = computed(() => resumableJobs.value.length > 0);

  const totalRowsPerSec = computed(() =>
    runningJobs.value.reduce((acc, j) => acc + (j.rowsPerSec || 0), 0)
  );

  const overallPercent = computed(() => {
    if (runningJobs.value.length === 0) return 100;
    const sum = runningJobs.value.reduce((acc, j) => acc + (j.percent || 0), 0);
    return Math.min(99, Math.round(sum / runningJobs.value.length));
  });

  async function refreshJobs() {
    if (pendingRefresh) return pendingRefresh;
    pendingRefresh = (async () => {
      try {
        const list = await tauriBridge.dbmsListDumpJobs();
        jobs.value = list;
      } catch {
        // Ignored outside Tauri runtime
      } finally {
        pendingRefresh = null;
      }
    })();
    return pendingRefresh;
  }

  let listenerInitPromise: Promise<void> | null = null;

  async function ensureListener() {
    if (listenerInitialized || typeof window === 'undefined') return;
    if (listenerInitPromise) return listenerInitPromise;

    listenerInitPromise = (async () => {
      await refreshJobs();

      try {
        await tauriBridge.onDbmsDumpProgress(async (evt: DbDumpProgressEvent) => {
          let job = jobs.value.find(j => j.id === evt.dumpId);
          if (!job) {
            await refreshJobs();
            job = jobs.value.find(j => j.id === evt.dumpId);
          }
          if (!job) return;

          // Guard against stale non-terminal events overwriting terminal states after async refresh
          if (TERMINAL_STATUSES.has(job.status) && !TERMINAL_STATUSES.has(evt.status)) {
            return;
          }
          // Allow explicit cross-window resume (paused/interrupted -> running when dumpedRows/elapsed progresses)
          if (evt.status === job.status && evt.dumpedRows < job.dumpedRows && evt.status === 'running') {
            return;
          }

          const prevStatus = job.status;
          if (evt.currentTable) {
            job.currentTable = evt.currentTable;
          }
          job.completedTables = evt.completedTables;
          if (evt.totalTables > 0) {
            job.totalTables = evt.totalTables;
          }
          job.dumpedRows = evt.dumpedRows;
          if (evt.estimatedTotalRows > 0) {
            job.estimatedTotalRows = evt.estimatedTotalRows;
          }
          job.bytesWritten = evt.bytesWritten;
          job.elapsedMs = evt.elapsedMs;
          job.rowsPerSec = evt.rowsPerSec;
          job.percent = evt.percent;
          job.status = evt.status;
          job.retryAttempt = evt.retryAttempt;
          job.maxRetries = evt.maxRetries;
          job.canResume = evt.canResume;
          if (evt.outputPath) {
            job.outputPath = evt.outputPath;
          }
          job.message = evt.message;

          if (prevStatus !== 'completed' && evt.status === 'completed') {
            dialogStore.showToast(
              `Dump "${job.databaseName}" selesai! (${Number(evt.dumpedRows).toLocaleString('id-ID')} baris)`,
              'success',
              4500
            );
          } else if (prevStatus !== 'interrupted' && evt.status === 'interrupted') {
            isTrayVisible.value = true;
            isMinimized.value = false;
            dialogStore.showToast(
              `Koneksi dump "${job.databaseName}" terputus — progress tersimpan di checkpoint, siap dilanjutkan kapan saja.`,
              'warning',
              5000
            );
          } else if (prevStatus !== 'error' && evt.status === 'error') {
            isTrayVisible.value = true;
            isMinimized.value = false;
            dialogStore.showToast(
              `Dump "${job.databaseName}" gagal: ${evt.message}`,
              'error',
              5000
            );
          }
        });
        listenerInitialized = true;
      } catch (err) {
        listenerInitialized = false;
        console.warn('Gagal mendaftarkan listener dbms-dump-progress:', err);
      } finally {
        listenerInitPromise = null;
      }
    })();
    return listenerInitPromise;
  }

  async function dispatchDump(params: {
    config: DbConnectionConfig;
    request: DbDumpRequest;
    databaseName: string;
    revealWhenDone: boolean;
    openFloatingTray?: boolean;
  }): Promise<DbDumpJobInfo> {
    await ensureListener();

    const info = await tauriBridge.dbmsDispatchDump(
      params.config,
      params.request,
      params.databaseName,
      params.revealWhenDone
    );

    const existingIdx = jobs.value.findIndex(j => j.id === info.id);
    if (existingIdx >= 0) {
      jobs.value[existingIdx] = info;
    } else {
      jobs.value.unshift(info);
    }

    if (params.openFloatingTray !== false) {
      isTrayVisible.value = true;
    }
    return info;
  }

  async function pauseJob(dumpId: string) {
    const job = jobs.value.find(j => j.id === dumpId);
    const prevMsg = job?.message;
    if (job) {
      job.message = 'Menyimpan checkpoint & menjeda stream...';
    }
    try {
      await tauriBridge.dbmsPauseDump(dumpId);
      await refreshJobs();
    } catch (err) {
      if (job && prevMsg !== undefined) {
        job.message = prevMsg;
      }
      throw err;
    }
  }

  async function resumeJob(dumpId: string) {
    await ensureListener();
    const updated = await tauriBridge.dbmsResumeDump(dumpId);
    const idx = jobs.value.findIndex(j => j.id === dumpId);
    if (idx >= 0) {
      jobs.value[idx] = updated;
    } else {
      jobs.value.unshift(updated);
    }
  }

  async function cancelJob(dumpId: string) {
    const job = jobs.value.find(j => j.id === dumpId);
    const label = job?.databaseName ? `"${job.databaseName}"` : 'ini';
    const ok = await dialogStore.confirm({
      title: 'Batalkan proses dump?',
      description:
        `Dump ${label} akan dihentikan dan checkpoint beserta file hasil dump yang belum selesai akan dihapus. ` +
        'Proses tidak bisa dilanjutkan lagi. Gunakan tombol Jeda jika ingin melanjutkan nanti.',
      confirmText: 'Ya, batalkan',
      cancelText: 'Lanjutkan dump',
      isDestructive: true,
    });
    if (!ok) return;
    await tauriBridge.dbmsCancelDump(dumpId);
    await refreshJobs();
  }

  async function revealJobOutput(dumpId: string) {
    const job = jobs.value.find(j => j.id === dumpId);
    if (!job || !job.outputPath) return;
    try {
      await tauriBridge.fsRevealInExplorer(job.outputPath);
    } catch (err: any) {
      dialogStore.showToast(`Gagal membuka lokasi file: ${err?.message || err}`, 'error', 3000);
    }
  }

  async function removeJob(dumpId: string, deleteCheckpoint = false) {
    await tauriBridge.dbmsRemoveDumpJob(dumpId, deleteCheckpoint);
    jobs.value = jobs.value.filter(j => j.id !== dumpId);
    if (jobs.value.length === 0) {
      isTrayVisible.value = false;
    }
  }

  async function clearFinishedJobs() {
    await tauriBridge.dbmsClearFinishedDumpJobs();
    await refreshJobs();
    if (jobs.value.length === 0) {
      isTrayVisible.value = false;
    }
  }

  function showTray(expand = true) {
    void ensureListener();
    isTrayVisible.value = true;
    if (expand) {
      isMinimized.value = false;
    }
  }

  function closeOrMinimizeTray() {
    if (hasRunningJobs.value || hasResumableJobs.value) {
      isMinimized.value = true;
    } else {
      isTrayVisible.value = false;
    }
  }

  return {
    jobs,
    isTrayVisible,
    isMinimized,
    runningJobs,
    resumableJobs,
    finishedJobs,
    hasRunningJobs,
    hasResumableJobs,
    totalRowsPerSec,
    overallPercent,
    ensureListener,
    refreshJobs,
    dispatchDump,
    pauseJob,
    resumeJob,
    cancelJob,
    revealJobOutput,
    removeJob,
    clearFinishedJobs,
    showTray,
    closeOrMinimizeTray,
  };
});
