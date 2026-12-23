import { defineStore } from 'pinia';
import { ref, computed } from 'vue';
import { tauriBridge } from '../services/tauriBridge.js';
import { useDialogStore } from './dialogStore.js';
import type {
  DbConnectionConfig,
  DbImportRequest,
  DbImportProgressEvent,
  DbImportJobInfo,
  DbImportStatus,
} from '../types/index.js';

export interface DbImportCompletionNotice {
  importId: string;
  windowKey: string;
  databaseName: string;
  fileName: string;
  at: number;
}

export const useDbImportQueueStore = defineStore('dbImportQueue', () => {
  const dialogStore = useDialogStore();

  const jobs = ref<DbImportJobInfo[]>([]);
  const isTrayVisible = ref(false);
  const isMinimized = ref(false);
  const lastCompleted = ref<DbImportCompletionNotice | null>(null);

  // null = main window (shows toasts for all jobs); string = dedicated window (shows only its own jobs)
  let toastWindowKey: string | null = null;
  let listenerInitialized = false;
  let pendingRefresh: Promise<void> | null = null;
  const lastSeenStatus = new Map<string, DbImportStatus>();

  const runningJobs = computed(() =>
    jobs.value.filter(j => j.status === 'running' || j.status === 'reconnecting')
  );
  const queuedJobs = computed(() =>
    jobs.value.filter(j => j.status === 'queued')
  );
  const pausedJobs = computed(() =>
    jobs.value.filter(j => j.status === 'paused')
  );
  const activeOrQueuedJobs = computed(() =>
    jobs.value.filter(
      j => j.status === 'queued' || j.status === 'running' || j.status === 'reconnecting'
    )
  );
  const finishedJobs = computed(() =>
    jobs.value.filter(
      j => j.status === 'completed' || j.status === 'cancelled' || j.status === 'error'
    )
  );

  const hasRunningJobs = computed(() => runningJobs.value.length > 0);
  const hasActiveOrQueuedJobs = computed(() => activeOrQueuedJobs.value.length > 0);
  const hasPausedJobs = computed(() => pausedJobs.value.length > 0);

  const totalRowsPerSec = computed(() =>
    runningJobs.value.reduce((acc, j) => acc + (j.rowsPerSec || 0), 0)
  );

  const overallPercent = computed(() => {
    const scope = [...runningJobs.value, ...queuedJobs.value];
    if (scope.length === 0) return 100;
    const totalBytes = scope.reduce((acc, j) => acc + (j.totalBytes || 0), 0);
    if (totalBytes > 0) {
      const readBytes = scope.reduce(
        (acc, j) => acc + Math.min(j.totalBytes || 0, j.bytesRead || 0),
        0
      );
      return Math.min(99, Math.round((readBytes / totalBytes) * 100));
    }
    const sum = scope.reduce((acc, j) => acc + (j.percent || 0), 0);
    return Math.min(99, Math.round(sum / scope.length));
  });

  function setToastScope(windowKey: string | null) {
    toastWindowKey = windowKey;
  }

  function shouldNotifyForWindow(windowKey: string): boolean {
    return toastWindowKey === null || toastWindowKey === windowKey;
  }

  function jobsForWindow(windowKey: string): DbImportJobInfo[] {
    if (!windowKey) return [];
    return jobs.value.filter(j => j.windowKey === windowKey);
  }

  function syncSeenStatuses(list: DbImportJobInfo[]) {
    const alive = new Set<string>();
    for (const j of list) {
      alive.add(j.id);
      if (!lastSeenStatus.has(j.id)) {
        lastSeenStatus.set(j.id, j.status);
      }
    }
    for (const id of lastSeenStatus.keys()) {
      if (!alive.has(id)) {
        lastSeenStatus.delete(id);
      }
    }
  }

  async function refreshJobs() {
    if (pendingRefresh) {
      return pendingRefresh;
    }
    pendingRefresh = (async () => {
      try {
        const list = await tauriBridge.dbmsListImportJobs();
        jobs.value = list;
        syncSeenStatuses(list);
        if (list.some(j => j.status === 'running' || j.status === 'reconnecting' || j.status === 'queued')) {
          isTrayVisible.value = true;
        }
      } catch {
        // Ignored outside Tauri runtime
      } finally {
        pendingRefresh = null;
      }
    })();
    return pendingRefresh;
  }

  const TERMINAL_STATUSES = new Set<DbImportStatus>(['completed', 'cancelled', 'error']);

  function applyProgressEvent(evt: DbImportProgressEvent): DbImportJobInfo | undefined {
    const job = jobs.value.find(j => j.id === evt.importId);
    if (!job) return undefined;

    // Guard against stale async events regressing terminal, paused, or newer running snapshots
    if (TERMINAL_STATUSES.has(job.status) && !TERMINAL_STATUSES.has(evt.status)) {
      return undefined;
    }
    if (job.status === 'paused' && evt.status === 'running') {
      return undefined;
    }
    if (
      evt.status === 'running' &&
      job.status === 'running' &&
      (evt.elapsedMs < job.elapsedMs || (evt.elapsedMs === job.elapsedMs && evt.bytesRead < job.bytesRead))
    ) {
      return undefined;
    }

    job.status = evt.status;
    job.bytesRead = evt.bytesRead;
    if (evt.totalBytes > 0) {
      job.totalBytes = evt.totalBytes;
    }
    job.statementsDone = evt.statementsDone;
    job.statementsFailed = evt.statementsFailed;
    job.rowsAffected = evt.rowsAffected;
    job.elapsedMs = evt.elapsedMs;
    job.rowsPerSec = evt.rowsPerSec;
    job.percent = evt.percent;
    job.resumeOffset = evt.resumeOffset;
    job.canResume = evt.canResume;
    job.retryAttempt = evt.retryAttempt;
    job.maxRetries = evt.maxRetries;
    job.currentStatementSecs = evt.currentStatementSecs;
    job.message = evt.message;
    if (evt.errorLogPath) {
      job.errorLogPath = evt.errorLogPath;
    }
    return job;
  }

  function handleTransition(job: DbImportJobInfo, prevStatus: DbImportStatus | undefined, evt: DbImportProgressEvent) {
    lastSeenStatus.set(job.id, evt.status);

    if (evt.status === 'running' && prevStatus !== 'running') {
      isTrayVisible.value = true;
    }
    if (evt.status === 'completed' && prevStatus !== 'completed') {
      lastCompleted.value = {
        importId: job.id,
        windowKey: job.windowKey,
        databaseName: job.databaseName,
        fileName: job.fileName,
        at: Date.now(),
      };
      if (shouldNotifyForWindow(job.windowKey)) {
        dialogStore.showToast(
          `Import "${job.fileName}" selesai (${Number(evt.rowsAffected).toLocaleString('id-ID')} baris).`,
          'success',
          4000
        );
      }
    } else if (evt.status === 'error' && prevStatus !== 'error') {
      isTrayVisible.value = true;
      isMinimized.value = false;
      if (shouldNotifyForWindow(job.windowKey)) {
        dialogStore.showToast(
          `Import "${job.fileName}" gagal: ${evt.message}`,
          'error',
          5000
        );
      }
    }
  }

  let listenerInitPromise: Promise<void> | null = null;

  async function ensureListener() {
    if (listenerInitialized || typeof window === 'undefined') return;
    if (listenerInitPromise) return listenerInitPromise;

    listenerInitPromise = (async () => {
      await refreshJobs();

      try {
        await tauriBridge.onDbmsImportProgress(async (evt: DbImportProgressEvent) => {
          let job = jobs.value.find(j => j.id === evt.importId);
          let prevStatus = lastSeenStatus.get(evt.importId);
          if (!job) {
            await refreshJobs();
            job = jobs.value.find(j => j.id === evt.importId);
            if (!job) return;
            // Use the refreshed status so late duplicate terminal events don't re-fire toasts
            prevStatus = lastSeenStatus.get(evt.importId) ?? job.status;
          } else {
            prevStatus = prevStatus ?? job.status;
          }

          const applied = applyProgressEvent(evt);
          if (applied) {
            handleTransition(applied, prevStatus, evt);
          }
        });
        listenerInitialized = true;
      } catch (err) {
        listenerInitialized = false;
        console.warn('Gagal mendaftarkan listener dbms-import-progress:', err);
      } finally {
        listenerInitPromise = null;
      }
    })();
    return listenerInitPromise;
  }

  async function enqueueBatch(params: {
    windowKey: string;
    config: DbConnectionConfig;
    requests: DbImportRequest[];
    maxConcurrentFiles: number;
    openFloatingTray?: boolean;
  }): Promise<DbImportJobInfo[]> {
    await ensureListener();

    const enqueued = await tauriBridge.dbmsImportEnqueueBatch(
      params.windowKey,
      params.config,
      params.requests,
      params.maxConcurrentFiles
    );

    for (const info of enqueued) {
      const idx = jobs.value.findIndex(j => j.id === info.id);
      if (idx >= 0) {
        jobs.value[idx] = info;
      } else {
        jobs.value.push(info);
      }
      if (!lastSeenStatus.has(info.id)) {
        lastSeenStatus.set(info.id, info.status);
      }
    }
    if (params.openFloatingTray !== false) {
      isTrayVisible.value = true;
    }
    return enqueued;
  }

  async function setConcurrency(windowKey: string, maxConcurrentFiles: number) {
    await tauriBridge.dbmsImportSetConcurrency(windowKey, maxConcurrentFiles);
  }

  async function pauseJob(importId: string) {
    const job = jobs.value.find(j => j.id === importId);
    if (job && (job.status === 'running' || job.status === 'reconnecting')) {
      job.message = 'Menyimpan posisi & menjeda import...';
    }
    await tauriBridge.dbmsImportStop(importId, false);
    await refreshJobs();
  }

  async function resumeJob(importId: string) {
    await ensureListener();
    const updated = await tauriBridge.dbmsImportResume(importId);
    const idx = jobs.value.findIndex(j => j.id === importId);
    if (idx >= 0) {
      jobs.value[idx] = updated;
    } else {
      jobs.value.push(updated);
    }
    lastSeenStatus.set(updated.id, updated.status);
    isTrayVisible.value = true;
  }

  async function cancelJob(importId: string) {
    const job = jobs.value.find(j => j.id === importId);
    const label = job?.fileName ? `"${job.fileName}"` : 'ini';
    const ok = await dialogStore.confirm({
      title: 'Batalkan proses import?',
      description:
        `Import ${label} akan dihentikan. Data yang sudah ter-commit ke database tidak otomatis di-rollback. ` +
        'Gunakan tombol Jeda jika ingin melanjutkan lagi nanti.',
      confirmText: 'Ya, batalkan',
      cancelText: 'Lanjutkan import',
      isDestructive: true,
    });
    if (!ok) return;
    await tauriBridge.dbmsImportStop(importId, true);
    await refreshJobs();
  }

  async function pauseAllInWindow(windowKey: string) {
    await tauriBridge.dbmsImportStopWindow(windowKey, false);
    await refreshJobs();
  }

  async function cancelAllInWindow(windowKey: string) {
    const scope = jobsForWindow(windowKey).filter(
      j => j.status === 'queued' || j.status === 'running' || j.status === 'reconnecting'
    );
    if (scope.length === 0) return;
    const ok = await dialogStore.confirm({
      title: `Batalkan ${scope.length} import aktif/antrian?`,
      description:
        'Semua import yang sedang berjalan dan yang masih antri di window ini akan dihentikan. ' +
        'Data yang sudah ter-commit ke database tetap ada.',
      confirmText: 'Ya, batalkan semua',
      cancelText: 'Kembali',
      isDestructive: true,
    });
    if (!ok) return;
    await tauriBridge.dbmsImportStopWindow(windowKey, true);
    await refreshJobs();
  }

  async function removeJob(importId: string) {
    await tauriBridge.dbmsRemoveImportJob(importId);
    jobs.value = jobs.value.filter(j => j.id !== importId);
    lastSeenStatus.delete(importId);
    if (jobs.value.length === 0) {
      isTrayVisible.value = false;
    }
  }

  async function clearFinishedJobs() {
    await tauriBridge.dbmsClearFinishedImportJobs();
    await refreshJobs();
    if (jobs.value.length === 0) {
      isTrayVisible.value = false;
    }
  }

  async function clearFinishedJobsInWindow(windowKey: string) {
    const targets = jobsForWindow(windowKey).filter(
      j => j.status === 'completed' || j.status === 'cancelled' || j.status === 'error'
    );
    if (targets.length === 0) return;
    await Promise.all(targets.map(j => tauriBridge.dbmsRemoveImportJob(j.id)));
    const targetIds = new Set(targets.map(j => j.id));
    jobs.value = jobs.value.filter(j => !targetIds.has(j.id));
    for (const id of targetIds) {
      lastSeenStatus.delete(id);
    }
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
    if (hasActiveOrQueuedJobs.value || hasPausedJobs.value) {
      isMinimized.value = true;
    } else {
      isTrayVisible.value = false;
    }
  }

  return {
    jobs,
    isTrayVisible,
    isMinimized,
    lastCompleted,
    runningJobs,
    queuedJobs,
    pausedJobs,
    activeOrQueuedJobs,
    finishedJobs,
    hasRunningJobs,
    hasActiveOrQueuedJobs,
    hasPausedJobs,
    totalRowsPerSec,
    overallPercent,
    setToastScope,
    jobsForWindow,
    ensureListener,
    refreshJobs,
    applyProgressEvent,
    enqueueBatch,
    setConcurrency,
    pauseJob,
    resumeJob,
    cancelJob,
    pauseAllInWindow,
    cancelAllInWindow,
    removeJob,
    clearFinishedJobs,
    clearFinishedJobsInWindow,
    showTray,
    closeOrMinimizeTray,
  };
});
