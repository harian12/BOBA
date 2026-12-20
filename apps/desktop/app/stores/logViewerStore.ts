import { defineStore } from 'pinia';
import { ref } from 'vue';

export type LogViewerFilter = 'all' | 'error' | 'dump' | 'import';

export interface OpenLogViewerOptions {
  filePath?: string | null;
  title?: string;
  initialFilter?: LogViewerFilter;
}

export const useLogViewerStore = defineStore('logViewer', () => {
  const isOpen = ref(false);
  const title = ref('Log Aplikasi & Error BOBA');
  const filePath = ref<string | null>(null);
  const initialFilter = ref<LogViewerFilter>('all');

  function open(opts: OpenLogViewerOptions = {}) {
    filePath.value = opts.filePath ?? null;
    title.value = opts.title ?? (opts.filePath ? 'Log Error File' : 'Log Aplikasi & Error BOBA');
    initialFilter.value = opts.initialFilter ?? 'all';
    isOpen.value = true;
  }

  function close() {
    isOpen.value = false;
  }

  return {
    isOpen,
    title,
    filePath,
    initialFilter,
    open,
    close,
  };
});
