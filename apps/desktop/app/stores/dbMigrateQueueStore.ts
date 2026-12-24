import { defineStore } from 'pinia';
import { ref, computed } from 'vue';
import { tauriBridge } from '../services/tauriBridge.js';
import { useDialogStore } from './dialogStore.js';
import type {
  DbConnectionConfig,
  DbMigrateJobInfo,
  DbMigrateProgressEvent,
  DbMigrateRequest,
  DbMigrateStatus,
} from '../types/index.js';

const TERMINAL_STATUSES = new Set<DbMigrateStatus>(['completed', 'cancelled', 'error']);

export const useDbMigrateQueueStore = defineStore('dbMigrateQueue', () => {
  const dialogStore = useDialogStore();

  const jobs = ref<DbMigrateJobInfo[]>([]);
  let toastWindowKey: string | null = null;
  let listenerInitialized = false;
  let listenerInitPromise: Promise<void> | null = null;
  let pendingRefresh: Promise<void> | null = null;
  const lastSeenStatus = new Map<string, DbMigrateStatus>();
  let nextLogKey = 1;

  function sortNewestFirst(list: DbMigrateJobInfo[]): DbMigrateJobInfo[] {
    return [...list].sort((a, b) => (b.startedAtMs || 0) - (a.startedAtMs || 0));
  }

  function ensureLogKeys(logs: DbMigrateJobInfo['objectLogs']) {
    for (const item of logs) {
      if (item.logKey == null) {
        item.logKey = nextLogKey++;
      }
    }
  }

  const runningJobs = computed(() =>
    jobs.value.filter(j => j.status === 'running' || j.status === 'reconnecting')
  );
  const pausedJobs = computed(() => jobs.value.filter(j => j.status === 'paused'));
  const finishedJobs = computed(() => jobs.value.filter(j => TERMINAL_STATUSES.has(j.status)));
  const hasRunningJobs = computed(() => runningJobs.value.length > 0);

  const overallPercent = computed(() => {
    if (runningJobs.value.length === 0) return 100;
    const sum = runningJobs.value.reduce((acc, j) => acc + (j.percent || 0), 0);
    return Math.min(99, Math.round(sum / runningJobs.value.length));
  });

  function setToastScope(windowKey: string | null) {
    toastWindowKey = windowKey;
  }

  function shouldNotifyForWindow(windowKey: string): boolean {
    return toastWindowKey === null || toastWindowKey === windowKey;
  }

  function jobsForWindow(windowKey: string): DbMigrateJobInfo[] {
    if (!windowKey) return [];
    return sortNewestFirst(jobs.value.filter(j => j.windowKey === windowKey));
  }

  async function refreshJobs() {
    if (pendingRefresh) return pendingRefresh;
    pendingRefresh = (async () => {
      try {
        const list = sortNewestFirst(await tauriBridge.dbmsListMigrateJobs());
        for (const j of list) {
          ensureLogKeys(j.objectLogs);
          if (!lastSeenStatus.has(j.id)) {
            lastSeenStatus.set(j.id, j.status);
          }
        }
        jobs.value = list;
      } catch {
        // Ignore outside Tauri runtime
      } finally {
        pendingRefresh = null;
      }
    })();
    return pendingRefresh;
  }

  function applyEvent(evt: DbMigrateProgressEvent): DbMigrateJobInfo | undefined {
    const job = jobs.value.find(j => j.id === evt.migrateId);
    if (!job) return undefined;

    const evtEpoch = evt.runEpoch ?? 0;
    const curEpoch = job.runEpoch ?? 0;
    const evtSeq = evt.eventSeq ?? 0;
    const curSeq = job.eventSeq ?? 0;

    // Reject stale events from an older epoch or earlier sequence within the same epoch
    if (evtEpoch > 0 && curEpoch > 0) {
      if (evtEpoch < curEpoch) return undefined;
      if (evtEpoch === curEpoch && evtSeq < curSeq) return undefined;
    }

    const sameEpoch = evtEpoch === 0 || curEpoch === 0 || evtEpoch === curEpoch;
    if (sameEpoch) {
      if (TERMINAL_STATUSES.has(job.status) && !TERMINAL_STATUSES.has(evt.status)) {
        return undefined;
      }
      if (job.status === 'paused' && evt.status === 'running') {
        return undefined;
      }
    }

    if (evtEpoch > 0) job.runEpoch = evtEpoch;
    job.eventSeq = evtSeq;
    job.phase = evt.phase;
    job.currentObject = evt.currentObject;
    job.completedObjects = evt.completedObjects;
    job.totalObjects = evt.totalObjects;
    job.migratedRows = evt.migratedRows;
    if (evt.estimatedTotalRows > 0) {
      job.estimatedTotalRows = evt.estimatedTotalRows;
    }
    job.bytesStreamed = evt.bytesStreamed;
    job.elapsedMs = evt.elapsedMs;
    job.rowsPerSec = evt.rowsPerSec;
    job.percent = evt.percent;
    job.status = evt.status;
    job.retryAttempt = evt.retryAttempt;
    job.maxRetries = evt.maxRetries;
    job.canResume = evt.canResume;
    job.message = evt.message;
    if (evt.objectLog) {
      job.objectLogs.push({ ...evt.objectLog, logKey: nextLogKey++ });
      if (job.objectLogs.length > 500) {
        job.objectLogs.splice(0, job.objectLogs.length - 500);
      }
    }
    return job;
  }

  function handleTransition(job: DbMigrateJobInfo, prev: DbMigrateStatus | undefined, evt: DbMigrateProgressEvent) {
    lastSeenStatus.set(job.id, evt.status);
    if (evt.status === 'completed' && prev !== 'completed') {
      if (shouldNotifyForWindow(job.windowKey)) {
        dialogStore.showToast(
          `Migrasi "${job.sourceDb}" -> "${job.targetDb}" selesai (${Number(evt.migratedRows).toLocaleString('id-ID')} baris).`,
          'success',
          4500
        );
      }
    } else if (evt.status === 'error' && prev !== 'error') {
      if (shouldNotifyForWindow(job.windowKey)) {
        dialogStore.showToast(
          `Migrasi "${job.sourceDb}" -> "${job.targetDb}" gagal: ${evt.message}`,
          'error',
          5500
        );
      }
    }
  }

  async function ensureListener() {
    if (listenerInitialized || typeof window === 'undefined') return;
    if (listenerInitPromise) return listenerInitPromise;

    listenerInitPromise = (async () => {
      await refreshJobs();
      try {
        await tauriBridge.onDbmsMigrateProgress(async (evt) => {
          let job = jobs.value.find(j => j.id === evt.migrateId);
          if (!job) {
            await refreshJobs();
            job = jobs.value.find(j => j.id === evt.migrateId);
          }
          if (!job) return;
          // Read prev AFTER any awaited refreshJobs so concurrent events don't use stale prev
          const prev = lastSeenStatus.get(evt.migrateId);
          const updated = applyEvent(evt);
          if (updated) {
            handleTransition(updated, prev, evt);
          }
        });
        listenerInitialized = true;
      } catch {
        // Ignore outside Tauri runtime
      } finally {
        listenerInitPromise = null;
      }
    })();
    return listenerInitPromise;
  }

  async function startMigration(
    sourceConfig: DbConnectionConfig,
    targetConfig: DbConnectionConfig,
    request: DbMigrateRequest
  ): Promise<DbMigrateJobInfo> {
    await ensureListener();
    const info = await tauriBridge.dbmsStartMigrate(sourceConfig, targetConfig, request);
    ensureLogKeys(info.objectLogs);
    const idx = jobs.value.findIndex(j => j.id === info.id);
    if (idx >= 0) {
      jobs.value[idx] = info;
    } else {
      jobs.value.unshift(info);
    }
    jobs.value = sortNewestFirst(jobs.value);
    lastSeenStatus.set(info.id, info.status);
    return info;
  }

  async function pauseJob(migrateId: string) {
    return await tauriBridge.dbmsPauseMigrate(migrateId);
  }

  async function resumeJob(migrateId: string) {
    const info = await tauriBridge.dbmsResumeMigrate(migrateId);
    ensureLogKeys(info.objectLogs);
    const idx = jobs.value.findIndex(j => j.id === info.id);
    if (idx >= 0) {
      jobs.value[idx] = info;
    } else {
      jobs.value.unshift(info);
    }
    jobs.value = sortNewestFirst(jobs.value);
    lastSeenStatus.set(info.id, info.status);
    return info;
  }

  async function cancelJob(migrateId: string) {
    return await tauriBridge.dbmsCancelMigrate(migrateId);
  }

  async function removeJob(migrateId: string) {
    const ok = await tauriBridge.dbmsRemoveMigrateJob(migrateId);
    if (ok) {
      jobs.value = jobs.value.filter(j => j.id !== migrateId);
      lastSeenStatus.delete(migrateId);
    }
    return ok;
  }

  async function clearFinishedJobs() {
    const removedIds = jobs.value
      .filter(j => TERMINAL_STATUSES.has(j.status))
      .map(j => j.id);
    await tauriBridge.dbmsClearFinishedMigrateJobs();
    jobs.value = jobs.value.filter(j => !TERMINAL_STATUSES.has(j.status));
    for (const id of removedIds) {
      lastSeenStatus.delete(id);
    }
  }

  return {
    jobs,
    runningJobs,
    pausedJobs,
    finishedJobs,
    hasRunningJobs,
    overallPercent,
    setToastScope,
    jobsForWindow,
    ensureListener,
    refreshJobs,
    startMigration,
    pauseJob,
    resumeJob,
    cancelJob,
    removeJob,
    clearFinishedJobs,
  };
});
