import { defineStore } from 'pinia';
import { ref, computed } from 'vue';
import { useVaultStore } from './vaultStore.js';
import { useSessionStore } from './sessionStore.js';
import { tauriBridge } from '../services/tauriBridge.js';
import type { DbConnectionConfig, DbSavedQuery } from '../types/index.js';

export const useDbmsStore = defineStore('dbms', () => {
  const vaultStore = useVaultStore();
  const sessionStore = useSessionStore();

  const isModalOpen = ref(false);
  const editingDbConfig = ref<DbConnectionConfig | null>(null);

  const databases = computed<DbConnectionConfig[]>(() => {
    return vaultStore.vault.databases || [];
  });

  const savedQueries = computed<DbSavedQuery[]>(() => {
    return vaultStore.vault.db_snippets || [];
  });

  function simpleHash(input: string): string {
    let h = 2166136261;
    for (let i = 0; i < input.length; i++) {
      h ^= input.charCodeAt(i);
      h = Math.imul(h, 16777619);
    }
    return (h >>> 0).toString(16).padStart(8, '0');
  }

  async function getErdLayoutPath(dbId: string, dbName: string): Promise<string> {
    const appData = await tauriBridge.getAppDataDir();
    const dir = `${appData}/erd-layouts`;
    await tauriBridge.fsCreateDir(dir).catch(() => {}); // ignore if exists
    const safeDbId = String(dbId || 'default').replace(/[^a-zA-Z0-9_-]/g, '_');
    const safeDbName = String(dbName || 'default').replace(/[^a-zA-Z0-9_-]/g, '_');
    const hash = simpleHash(`${dbId}\0${dbName}`);
    return `${dir}/erd_layout_${safeDbId}_${safeDbName}_${hash}.json`;
  }

  async function loadErdLayout(dbId: string, dbName: string): Promise<Record<string, { x: number; y: number }>> {
    try {
      const path = await getErdLayoutPath(dbId, dbName);
      const content = await tauriBridge.fsReadTextFile(path);
      const parsed = JSON.parse(content);
      return parsed?.tables || {};
    } catch (e) {
      // File doesn't exist or invalid JSON
      return {};
    }
  }

  async function saveErdLayout(dbId: string, dbName: string, tables: Record<string, { x: number; y: number }>) {
    try {
      const path = await getErdLayoutPath(dbId, dbName);
      const content = JSON.stringify({ tables }, null, 2);
      await tauriBridge.fsWriteTextFile(path, content);
    } catch (e) {
      console.error('Failed to save ERD layout', e);
    }
  }

  async function saveDatabase(config: DbConnectionConfig) {
    if (!vaultStore.vault.databases) {
      vaultStore.vault.databases = [];
    }

    const idx = vaultStore.vault.databases.findIndex(d => d.id === config.id);
    if (idx >= 0) {
      vaultStore.vault.databases[idx] = { ...config };
    } else {
      vaultStore.vault.databases.push({ ...config });
    }

    await vaultStore.persist(true);
  }

  async function removeDatabase(id: string) {
    if (!vaultStore.vault.databases) return;
    vaultStore.vault.databases = vaultStore.vault.databases.filter(d => d.id !== id);
    await vaultStore.persist(true);
  }

  async function saveSavedQuery(queryItem: DbSavedQuery) {
    if (!vaultStore.vault.db_snippets) {
      vaultStore.vault.db_snippets = [];
    }

    const idx = vaultStore.vault.db_snippets.findIndex(q => q.id === queryItem.id);
    if (idx >= 0) {
      vaultStore.vault.db_snippets[idx] = { ...queryItem };
    } else {
      vaultStore.vault.db_snippets.push({ ...queryItem });
    }

    await vaultStore.persist(true);
  }

  async function removeSavedQuery(id: string) {
    if (!vaultStore.vault.db_snippets) return;
    vaultStore.vault.db_snippets = vaultStore.vault.db_snippets.filter(q => q.id !== id);
    await vaultStore.persist(true);
  }

  function openNewModal(folderId: string | null = null) {
    editingDbConfig.value = folderId ? ({ folder_id: folderId } as any) : null;
    isModalOpen.value = true;
  }

  function openEditModal(config: DbConnectionConfig) {
    editingDbConfig.value = { ...config };
    isModalOpen.value = true;
  }

  function connectDatabase(config: DbConnectionConfig) {
    sessionStore.openDbmsTab(config);
  }

  return {
    isModalOpen,
    editingDbConfig,
    databases,
    savedQueries,
    saveDatabase,
    removeDatabase,
    saveSavedQuery,
    removeSavedQuery,
    loadErdLayout,
    saveErdLayout,
    openNewModal,
    openEditModal,
    connectDatabase,
  };
});
