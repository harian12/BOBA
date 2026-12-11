import { defineStore } from 'pinia';
import { ref } from 'vue';
import { tauriBridge } from '../services/tauriBridge.js';
import { useVaultStore } from './vaultStore.js';
import { safeSetItem, safeGetItem } from '../utils/safeStorage';

export const useSyncStore = defineStore('sync', () => {
  const serverUrl = ref<string>(safeGetItem('boba_server_url') || 'http://localhost:8787');
  const token = ref<string>(safeGetItem('boba_auth_token') || '');
  const refreshToken = ref<string>(safeGetItem('boba_refresh_token') || '');
  const userEmail = ref<string>(safeGetItem('boba_user_email') || '');
  const userId = ref<string>(safeGetItem('boba_user_id') || '');
  const userSalt = ref<string>(safeGetItem('boba_user_salt') || '');
  
  const isSyncing = ref(false);
  const lastSyncTime = ref<string | null>(safeGetItem('boba_last_sync_time') || null);
  const syncError = ref<string | null>(null);
  const hasConflict = ref(false);

  let debounceTimer: any = null;
  let periodicTimer: any = null;
  let refreshPromise: Promise<boolean> | null = null;

  function applyAuthSession(res: any, fallbackEmail?: string, fallbackSalt?: string) {
    token.value = res.token;
    if (res.refreshToken) {
      refreshToken.value = res.refreshToken;
      safeSetItem('boba_refresh_token', res.refreshToken);
    }
    userEmail.value = res.email || fallbackEmail || userEmail.value;
    userId.value = res.userId || userId.value;
    userSalt.value = res.salt || fallbackSalt || userSalt.value;

    safeSetItem('boba_auth_token', token.value);
    safeSetItem('boba_user_email', userEmail.value);
    if (userId.value) safeSetItem('boba_user_id', userId.value);
    if (userSalt.value) safeSetItem('boba_user_salt', userSalt.value);
  }

  function clearAuthSession() {
    stopPeriodicSync();
    token.value = '';
    refreshToken.value = '';
    userEmail.value = '';
    userId.value = '';
    localStorage.removeItem('boba_auth_token');
    localStorage.removeItem('boba_refresh_token');
    localStorage.removeItem('boba_user_email');
    localStorage.removeItem('boba_user_id');
  }

  function isUnauthorizedError(err: unknown): boolean {
    const msg = String(err);
    return msg.includes('401') || msg.includes('UNAUTHORIZED');
  }

  async function refreshAuthToken(): Promise<boolean> {
    if (!refreshToken.value) return false;
    if (refreshPromise) return refreshPromise;

    refreshPromise = (async () => {
      try {
        const res = await tauriBridge.syncRefresh(serverUrl.value, refreshToken.value);
        applyAuthSession(res);
        return true;
      } catch (err) {
        if (isUnauthorizedError(err)) {
          clearAuthSession();
          syncError.value = 'Sesi login Cloud Sync kedaluwarsa. Silakan login ulang.';
        }
        return false;
      } finally {
        refreshPromise = null;
      }
    })();

    return refreshPromise;
  }

  async function withTokenRefresh<T>(fn: (activeToken: string) => Promise<T>): Promise<T> {
    try {
      return await fn(token.value);
    } catch (err) {
      if (isUnauthorizedError(err) && await refreshAuthToken()) {
        return await fn(token.value);
      }
      throw err;
    }
  }

  function setServerUrl(url: string) {
    serverUrl.value = url;
    safeSetItem('boba_server_url', url);
  }

  async function register(email: string, passwordHash: string) {
    syncError.value = null;
    try {
      const generatedSalt = Math.random().toString(36).substring(2, 18);
      const res: any = await tauriBridge.syncRegister(
        serverUrl.value,
        email,
        passwordHash,
        generatedSalt
      );

      applyAuthSession(res, email, generatedSalt);

      const vaultStore = useVaultStore();
      // Master password murni dari input user lokal, BUKAN password akun cloud
      if (vaultStore.masterPassword) {
        await tauriBridge.initOrUnlockVault(vaultStore.masterPassword, userSalt.value);
        vaultStore.salt = userSalt.value;
      }

      startPeriodicSync();
      return true;
    } catch (err: any) {
      syncError.value = String(err);
      throw err;
    }
  }

  async function login(email: string, passwordHash: string) {
    syncError.value = null;
    try {
      const res: any = await tauriBridge.syncLogin(serverUrl.value, email, passwordHash);
      applyAuthSession(res, email);

      const vaultStore = useVaultStore();
      // Re-init master key di Rust hanya jika master password lokal sudah dimasukkan
      if (vaultStore.masterPassword) {
        await tauriBridge.initOrUnlockVault(vaultStore.masterPassword, userSalt.value || 'boba_default_offline_salt_123');
        vaultStore.salt = userSalt.value;
      }

      // Auto-pull remote vault after login (jika master password cocok, akan otomatis terdekripsi; jika beda/belum ada, tangani di UI)
      await forcePullRemote();
      startPeriodicSync();

      return true;
    } catch (err: any) {
      syncError.value = String(err);
      throw err;
    }
  }

  function logout() {
    const activeRefresh = refreshToken.value;
    const activeServer = serverUrl.value;
    clearAuthSession();
    if (activeRefresh) {
      tauriBridge.syncLogout(activeServer, activeRefresh).catch(() => {});
    }
  }

  async function forcePullRemote(customPassword?: string) {
    if (!token.value && !refreshToken.value) return;
    const vaultStore = useVaultStore();

    isSyncing.value = true;
    syncError.value = null;
    try {
      if (customPassword) {
        await tauriBridge.initOrUnlockVault(customPassword, userSalt.value || 'boba_default_offline_salt_123');
        vaultStore.masterPassword = customPassword;
      }
      const pullRes: any = await withTokenRefresh((t) => tauriBridge.syncPullVault(serverUrl.value, t));
      if (pullRes && pullRes.encryptedData) {
        const remoteVault = await tauriBridge.decryptRemoteVaultBlob(pullRes.encryptedData);
        if (remoteVault) {
          vaultStore.vault = remoteVault;
          vaultStore.vault.vault_version = pullRes.version || 0;
          vaultStore.isDirty = false;
          vaultStore.isUnlocked = true;
          await vaultStore.persist(false);
        }
      }
      const now = new Date().toLocaleTimeString();
      lastSyncTime.value = now;
      safeSetItem('boba_last_sync_time', now);
      hasConflict.value = false;
    } catch (err: any) {
      const errStr = String(err);
      if (errStr.includes('aead::Error') || errStr.includes('Decryption error') || errStr.includes('incorrect')) {
        syncError.value = 'Master Password lokal tidak cocok untuk mendekripsi data server.';
      } else if (isUnauthorizedError(err)) {
        syncError.value = 'Sesi login Cloud Sync kedaluwarsa. Silakan login ulang.';
      } else {
        syncError.value = 'Gagal menarik data dari server: ' + errStr;
      }
    } finally {
      isSyncing.value = false;
    }
  }

  async function syncVault() {
    if ((!token.value && !refreshToken.value) || isSyncing.value) return;
    const vaultStore = useVaultStore();
    if (!vaultStore.isUnlocked) return;

    isSyncing.value = true;
    syncError.value = null;
    hasConflict.value = false;

    try {
      // 1. Pull metadata dari remote
      const pullRes: any = await withTokenRefresh((t) => tauriBridge.syncPullVault(serverUrl.value, t));
      const remoteVersion = pullRes ? (pullRes.version || 0) : 0;
      const hasLocalItems =
        vaultStore.vault.sessions.length > 0 ||
        (vaultStore.vault.databases?.length || 0) > 0 ||
        (vaultStore.vault.keys?.length || 0) > 0;

      // Kasus 1: Lokal ada perubahan baru (isDirty) -> PUSH ke server dengan expected_version lokal
      if (vaultStore.isDirty || (hasLocalItems && remoteVersion === 0)) {
        const expectedVersion = remoteVersion === 0 ? 0 : (vaultStore.vault.vault_version || 0);
        if (remoteVersion > expectedVersion && expectedVersion > 0) {
          hasConflict.value = true;
          syncError.value = 'Versi di server telah berubah dari device lain.';
          return;
        }
        const cleanVault = JSON.parse(JSON.stringify(vaultStore.vault));
        const newVersion = await withTokenRefresh((t) =>
          tauriBridge.syncPushVault(
            serverUrl.value,
            t,
            cleanVault,
            expectedVersion
          )
        );
        vaultStore.vault.vault_version = newVersion;
        vaultStore.isDirty = false;
        await vaultStore.persist(false);
      }
      // Kasus 2: Server lebih baru dan lokal tidak diubah -> PULL dari server
      else if (pullRes && pullRes.encryptedData && remoteVersion > vaultStore.vault.vault_version) {
        const remoteVault = await tauriBridge.decryptRemoteVaultBlob(pullRes.encryptedData);
        if (remoteVault) {
          vaultStore.vault = remoteVault;
          vaultStore.vault.vault_version = remoteVersion;
          vaultStore.isDirty = false;
          await vaultStore.persist(false);
        }
      }
      // Kasus 3: Jika lokal kosong dan server memiliki data -> PULL
      else if (!hasLocalItems && pullRes && pullRes.encryptedData) {
        const remoteVault = await tauriBridge.decryptRemoteVaultBlob(pullRes.encryptedData);
        if (remoteVault) {
          vaultStore.vault = remoteVault;
          vaultStore.vault.vault_version = remoteVersion;
          vaultStore.isDirty = false;
          await vaultStore.persist(false);
        }
      }

      const now = new Date().toLocaleTimeString();
      lastSyncTime.value = now;
      safeSetItem('boba_last_sync_time', now);
    } catch (err: any) {
      const errStr = String(err);
      if (errStr.includes('VERSION_CONFLICT') || errStr.includes('CONFLICT') || errStr.includes('409')) {
        hasConflict.value = true;
        syncError.value = 'Versi di server telah berubah dari device lain.';
      } else if (isUnauthorizedError(err)) {
        syncError.value = 'Sesi login Cloud Sync kedaluwarsa. Silakan login ulang.';
      } else if (errStr.includes('aead::Error') || errStr.includes('Decryption error')) {
        syncError.value = 'Master Password tidak cocok dengan data server.';
      } else {
        syncError.value = errStr;
      }
    } finally {
      isSyncing.value = false;
    }
  }

  // Trigger background auto-sync with debouncing
  function triggerAutoSync(debounceMs = 1500) {
    if (!token.value && !refreshToken.value) return;
    if (debounceTimer) {
      clearTimeout(debounceTimer);
    }
    debounceTimer = setTimeout(() => {
      syncVault();
    }, debounceMs);
  }

  // Background sync loop (check remote changes every 30s)
  function startPeriodicSync() {
    stopPeriodicSync();
    if (!token.value && !refreshToken.value) return;
    periodicTimer = setInterval(() => {
      syncVault();
    }, 30000);
  }

  function stopPeriodicSync() {
    if (periodicTimer) {
      clearInterval(periodicTimer);
      periodicTimer = null;
    }
  }

  async function forcePushLocal() {
    if (!token.value && !refreshToken.value) return;
    const vaultStore = useVaultStore();
    if (!vaultStore.isUnlocked) return;

    isSyncing.value = true;
    syncError.value = null;
    try {
      const pullRes: any = await withTokenRefresh((t) => tauriBridge.syncPullVault(serverUrl.value, t)).catch((err) => {
        if (isUnauthorizedError(err)) throw err;
        return { version: 0 };
      });
      const expectedVersion = pullRes ? (pullRes.version || 0) : 0;

      const cleanVault = JSON.parse(JSON.stringify(vaultStore.vault));
      const newVersion = await withTokenRefresh((t) =>
        tauriBridge.syncPushVault(
          serverUrl.value,
          t,
          cleanVault,
          expectedVersion
        )
      );

      vaultStore.vault.vault_version = newVersion;
      vaultStore.isDirty = false;
      await vaultStore.persist(false);
      hasConflict.value = false;

      const now = new Date().toLocaleTimeString();
      lastSyncTime.value = now;
      safeSetItem('boba_last_sync_time', now);
    } catch (err: any) {
      syncError.value = isUnauthorizedError(err)
        ? 'Sesi login Cloud Sync kedaluwarsa. Silakan login ulang.'
        : String(err);
    } finally {
      isSyncing.value = false;
    }
  }

  return {
    serverUrl,
    token,
    refreshToken,
    userEmail,
    userId,
    userSalt,
    isSyncing,
    lastSyncTime,
    syncError,
    hasConflict,
    setServerUrl,
    register,
    login,
    logout,
    refreshAuthToken,
    syncVault,
    syncNow: syncVault,
    triggerAutoSync,
    startPeriodicSync,
    stopPeriodicSync,
    forcePullRemote,
    forcePushLocal,
  };
});
