<template>
  <div
    v-if="!vaultStore.isUnlocked"
    class="fixed inset-0 bg-boba-950/90 backdrop-blur-md z-50 flex items-center justify-center p-4 select-none"
    @click="handleBackdropClick"
  >
    <div class="bg-boba-900 border border-boba-700 rounded-xl max-w-md w-full p-6 shadow-2xl space-y-6">
      <div class="flex items-center space-x-3">
        <img src="/logo.png" alt="BOBA" class="w-10 h-10 rounded-lg" />
        <div>
          <h2 class="text-xl font-bold text-slate-100">Proteksi Data BOBA</h2>
          <p class="text-xs text-slate-400">
            {{ hasExistingVault ? 'Masukkan Master Password untuk membuka sesi' : 'Buat Master Password untuk mengamankan data' }}
          </p>
        </div>
      </div>

      <form @submit.prevent="handleUnlock" class="space-y-4">
        <div>
          <label class="block text-xs font-semibold text-slate-300 mb-1.5 uppercase tracking-wider">
            {{ hasExistingVault ? 'Master Password' : 'Buat Master Password Baru' }}
          </label>
          <input
            ref="passwordInputRef"
            v-model="passwordInput"
            v-focus
            type="password"
            autofocus
            placeholder="Ketik password master..."
            required
            class="w-full bg-boba-950 border border-boba-700 focus:border-boba-accent rounded-lg px-3 py-2 text-sm text-slate-100 placeholder-slate-600 focus:outline-none transition-colors"
          />
        </div>

        <div v-if="errorMessage" class="text-xs text-rose-400 bg-rose-950/40 border border-rose-900/50 rounded-lg p-2.5 space-y-2">
          <div>{{ errorMessage }}</div>
          <button
            type="button"
            @click="handleResetVault"
            class="text-[11px] text-rose-300 underline hover:text-white font-medium"
          >
            Lupa password? Reset data lokal & buat proteksi data baru
          </button>
        </div>

        <button
          type="submit"
          :disabled="loading"
          class="w-full bg-boba-accent hover:bg-boba-accent-hover text-white font-medium py-2 rounded-lg text-sm transition duration-150 disabled:opacity-50 flex items-center justify-center space-x-2 shadow-lg"
        >
          <span v-if="loading">Membuka Enkripsi...</span>
          <span v-else>{{ hasExistingVault ? 'Buka BOBA' : 'Simpan & Buka BOBA' }}</span>
        </button>
      </form>

      <div class="border-t border-boba-800 pt-4 text-center">
        <p class="text-xs text-slate-500">
          Password ini digunakan untuk mengenkripsi semua data SSH secara lokal (AES-256-GCM). Jangan sampai lupa.
        </p>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, watch, onMounted, onUnmounted, nextTick } from 'vue';
import { useVaultStore } from '../stores/vaultStore.js';
import { useSyncStore } from '../stores/syncStore.js';
import { useDialogStore } from '../stores/dialogStore.js';
import { tauriBridge } from '../services/tauriBridge.js';
import { safeSetItem } from '../utils/safeStorage';

const vaultStore = useVaultStore();
const syncStore = useSyncStore();
const dialogStore = useDialogStore();

const passwordInput = ref('');
const errorMessage = ref('');
const loading = ref(false);
const hasExistingVault = ref(false);
const passwordInputRef = ref<HTMLInputElement | null>(null);

function focusPasswordInput() {
  nextTick(() => {
    passwordInputRef.value?.focus();
  });
  setTimeout(() => {
    passwordInputRef.value?.focus();
  }, 50);
}

const vFocus = {
  mounted: (el: HTMLInputElement) => {
    el.focus();
    setTimeout(() => el.focus(), 50);
  },
};

function onWindowFocus() {
  if (!vaultStore.isUnlocked) {
    focusPasswordInput();
  }
}

function handleGlobalKeyDown(e: KeyboardEvent) {
  if (vaultStore.isUnlocked) return;
  if (document.activeElement !== passwordInputRef.value) {
    if ((e.target as HTMLElement)?.closest('button, a, [role="dialog"]')) return;
    passwordInputRef.value?.focus();
  }
}

function handleBackdropClick(e: MouseEvent) {
  const target = e.target as HTMLElement | null;
  if (target && !target.closest('button, a, input, [role="dialog"]')) {
    focusPasswordInput();
  }
}

watch(
  () => vaultStore.isUnlocked,
  (unlocked) => {
    if (!unlocked) {
      errorMessage.value = '';
      passwordInput.value = '';
      focusPasswordInput();
    }
  }
);

onMounted(async () => {
  const localBlob = localStorage.getItem('boba_local_vault_blob');
  if (localBlob) {
    hasExistingVault.value = true;
  } else {
    const diskBlob = await tauriBridge.loadLocalVault().catch(() => null);
    hasExistingVault.value = !!diskBlob;
  }
  if (!localStorage.getItem('boba_user_salt')) {
    safeSetItem('boba_user_salt', 'boba_default_offline_salt_123');
  }

  focusPasswordInput();
  window.addEventListener('focus', onWindowFocus);
  window.addEventListener('keydown', handleGlobalKeyDown);
});

onUnmounted(() => {
  window.removeEventListener('focus', onWindowFocus);
  window.removeEventListener('keydown', handleGlobalKeyDown);
});

async function handleUnlock() {
  if (!passwordInput.value) return;
  loading.value = true;
  errorMessage.value = '';

  try {
    const localBlob = localStorage.getItem('boba_local_vault_blob') || undefined;
    const userSalt = syncStore.userSalt || localStorage.getItem('boba_user_salt') || 'boba_default_offline_salt_123';

    await vaultStore.unlock(passwordInput.value, userSalt, localBlob);
    passwordInput.value = '';
    
    // Auto-sync jika token ada
    if (syncStore.token) {
      syncStore.syncNow();
    }
  } catch (err: any) {
    errorMessage.value = 'Password salah. Tidak dapat mendekripsi data yang tersimpan.';
    focusPasswordInput();
    passwordInputRef.value?.select();
  } finally {
    loading.value = false;
  }
}

async function handleResetVault() {
  const confirmed = await dialogStore.confirm({
    title: 'Reset Proteksi Data Lokal?',
    description: 'Yakin ingin mereset proteksi data lokal? Data sesi lokal pada perangkat ini akan dibersihkan agar Anda dapat mengatur Master Password baru.',
    confirmText: 'Reset Proteksi',
    isDestructive: true,
  });
  if (!confirmed) return;

  await vaultStore.resetLocal();
  hasExistingVault.value = false;
  errorMessage.value = '';
  passwordInput.value = '';
  focusPasswordInput();
}
</script>
