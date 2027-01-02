<template>
  <div v-if="isOpen" class="fixed inset-0 bg-boba-950/80 backdrop-blur-sm z-40 flex items-center justify-center p-4">
    <div class="bg-boba-900 border border-boba-700 rounded-xl max-w-xl w-full p-6 shadow-2xl space-y-5 max-h-[90vh] flex flex-col">
      <div class="flex items-center justify-between border-b border-boba-800 pb-3 shrink-0">
        <h3 class="text-lg font-bold text-slate-100">{{ isEditing ? 'Edit Session' : 'New SSH Session' }}</h3>
        <button @click="$emit('close')" class="text-slate-400 hover:text-slate-200">✕</button>
      </div>

      <!-- Navigation Tabs in Modal -->
      <div class="flex border-b border-boba-800 shrink-0">
        <button
          @click="activeTab = 'general'"
          :class="['px-4 py-2 text-xs font-semibold border-b-2 transition', activeTab === 'general' ? 'border-boba-accent text-boba-accent' : 'border-transparent text-slate-400 hover:text-slate-200']"
        >
          General & Auth
        </button>
        <button
          @click="activeTab = 'commands'"
          :class="['px-4 py-2 text-xs font-semibold border-b-2 transition flex items-center space-x-1.5', activeTab === 'commands' ? 'border-boba-accent text-boba-accent' : 'border-transparent text-slate-400 hover:text-slate-200']"
        >
          <Icon icon="lucide:terminal" class="w-3.5 h-3.5 text-amber-400" />
          <span>Quick Commands</span>
          <span v-if="form.snippets && form.snippets.length > 0" class="px-1.5 py-0.2 bg-boba-800 rounded-full text-[10px]">
            {{ form.snippets.length }}
          </span>
        </button>
      </div>

      <div class="flex-1 overflow-y-auto space-y-4 pr-1">
        <!-- Tab 1: General & Auth -->
        <form v-show="activeTab === 'general'" id="sessionForm" @submit.prevent="handleSubmit" class="space-y-4">
          <div>
            <label class="block text-xs font-semibold text-slate-300 mb-1">Session Name</label>
            <input
              v-model="form.name"
              type="text"
              placeholder="e.g. Production Web 01"
              required
              class="w-full bg-boba-950 border border-boba-700 focus:border-boba-accent rounded-lg px-3 py-1.5 text-sm text-slate-100 focus:outline-none"
            />
          </div>

          <div class="grid grid-cols-3 gap-3">
            <div class="col-span-2">
              <label class="block text-xs font-semibold text-slate-300 mb-1">Host / IP</label>
              <input
                v-model="form.host"
                type="text"
                placeholder="192.168.1.100"
                required
                class="w-full bg-boba-950 border border-boba-700 focus:border-boba-accent rounded-lg px-3 py-1.5 text-sm text-slate-100 focus:outline-none"
              />
            </div>
            <div>
              <label class="block text-xs font-semibold text-slate-300 mb-1">Port</label>
              <input
                v-model.number="form.port"
                type="number"
                required
                class="w-full bg-boba-950 border border-boba-700 focus:border-boba-accent rounded-lg px-3 py-1.5 text-sm text-slate-100 focus:outline-none"
              />
            </div>
          </div>

          <div>
            <label class="block text-xs font-semibold text-slate-300 mb-1">Username</label>
            <input
              v-model="form.username"
              type="text"
              placeholder="root / ubuntu / anaverse"
              required
              class="w-full bg-boba-950 border border-boba-700 focus:border-boba-accent rounded-lg px-3 py-1.5 text-sm text-slate-100 focus:outline-none"
            />
          </div>

          <div class="space-y-2">
            <label class="block text-xs font-semibold text-slate-300 mb-1">Authentication Method</label>
            <div class="flex space-x-4 text-xs">
              <label class="flex items-center space-x-2 cursor-pointer">
                <input type="radio" value="password" v-model="form.auth_type" class="text-boba-accent focus:ring-0" />
                <span>Password</span>
              </label>
              <label class="flex items-center space-x-2 cursor-pointer">
                <input type="radio" value="key" v-model="form.auth_type" class="text-boba-accent focus:ring-0" />
                <span>SSH Private Key</span>
              </label>
            </div>

            <div v-if="form.auth_type === 'password'" class="space-y-1.5">
              <div class="relative flex items-center">
                <input
                  v-model="form.password"
                  :type="passwordRevealed ? 'text' : 'password'"
                  placeholder="Enter SSH password"
                  class="w-full bg-boba-950 border border-boba-700 focus:border-boba-accent rounded-lg pl-3 pr-20 py-1.5 text-sm text-slate-100 focus:outline-none font-mono"
                />
                <div class="absolute right-1.5 flex items-center space-x-1">
                  <button
                    v-if="passwordRevealed && form.password"
                    type="button"
                    @click="copySshPassword"
                    class="p-1 text-slate-400 hover:text-emerald-400 rounded transition cursor-pointer"
                    title="Salin password SSH"
                  >
                    <Icon icon="lucide:copy" class="w-3.5 h-3.5" />
                  </button>
                  <button
                    type="button"
                    @click="handleTogglePasswordVisibility"
                    class="p-1 text-slate-400 hover:text-slate-200 rounded transition cursor-pointer"
                    :title="passwordRevealed ? 'Sembunyikan password' : (requiresVaultVerifyToReveal ? 'Verifikasi Master Password / PIN Vault untuk menampilkan' : 'Tampilkan password')"
                  >
                    <Icon :icon="passwordRevealed ? 'lucide:eye-off' : 'lucide:eye'" class="w-4 h-4" />
                  </button>
                </div>
              </div>
              <p v-if="requiresVaultVerifyToReveal && !passwordRevealed" class="text-[10px] text-slate-500 flex items-center space-x-1">
                <Icon icon="lucide:lock" class="w-3 h-3 text-slate-500" />
                <span>Klik ikon mata untuk verifikasi Master Password / PIN Vault sebelum menampilkan password.</span>
              </p>
            </div>

            <div v-else class="space-y-3 bg-boba-950/40 p-3 rounded-lg border border-boba-800">
              <!-- Stored Key Selection -->
              <div v-if="vaultStore.vault.keys.length > 0">
                <label class="block text-[11px] text-slate-400 mb-1">Stored Key</label>
                <select
                  v-model="form.key_id"
                  class="w-full bg-boba-950 border border-boba-700 focus:border-boba-accent rounded-lg px-3 py-1.5 text-xs text-slate-100 focus:outline-none"
                >
                  <option :value="undefined">Import new key from file or paste</option>
                  <option v-for="k in vaultStore.vault.keys" :key="k.id" :value="k.id">{{ k.name }}</option>
                </select>
              </div>

              <!-- Import from File / Direct input -->
              <div v-if="!form.key_id" class="space-y-2">
                <div class="flex items-center justify-between">
                  <label class="block text-[11px] font-semibold text-slate-300">Load Private Key from File</label>
                  <label class="cursor-pointer px-2.5 py-1 bg-boba-800 hover:bg-boba-700 border border-boba-700 text-slate-200 text-xs rounded transition flex items-center space-x-1">
                    <span>📂 Choose File...</span>
                    <input
                      type="file"
                      @change="handleFileInput"
                      class="hidden"
                      accept=".pem,.key,.pub,id_rsa,id_ed25519,id_ecdsa,*"
                    />
                  </label>
                </div>

                <div>
                  <textarea
                    v-model="rawKeyInput"
                    placeholder="-----BEGIN OPENSSH PRIVATE KEY-----&#10;..."
                    rows="4"
                    class="w-full bg-boba-950 border border-boba-700 focus:border-boba-accent rounded-lg p-2 font-mono text-[11px] text-slate-100 focus:outline-none"
                  ></textarea>
                </div>
                <div>
                  <label class="block text-[11px] text-slate-400 mb-0.5">Key Passphrase (Optional)</label>
                  <input
                    v-model="keyPassphrase"
                    type="password"
                    placeholder="If key is encrypted with passphrase"
                    class="w-full bg-boba-950 border border-boba-700 focus:border-boba-accent rounded-lg px-3 py-1 text-xs text-slate-100 focus:outline-none"
                  />
                </div>
              </div>
            </div>
          </div>

          <div class="space-y-2 pt-2 border-t border-boba-800/60">
            <div class="flex items-center space-x-2">
              <input type="checkbox" id="sftpAuto" v-model="form.sftp_auto_open" class="rounded bg-boba-950 border-boba-700 text-boba-accent focus:ring-0" />
              <label for="sftpAuto" class="text-xs text-slate-300 cursor-pointer">Auto-open SFTP Explorer on connection</label>
            </div>

            <div class="flex items-center space-x-2">
              <input type="checkbox" id="sftpSudo" v-model="form.sftp_sudo" class="rounded bg-boba-950 border-boba-700 text-boba-accent focus:ring-0" />
              <label for="sftpSudo" class="text-xs text-slate-300 flex items-center space-x-1 cursor-pointer">
                <span>🛡️ Sudo SFTP (Root Privileges)</span>
              </label>
            </div>
            <div v-if="form.sftp_sudo" class="pl-5 space-y-1">
              <p class="text-[10px] text-slate-400">
                Menjalankan SFTP dengan sudo agar bisa membuka & mengedit direktori root/user lain. Server memerlukan user memiliki <code class="text-amber-300 font-mono">NOPASSWD</code> di sudoers.
              </p>
              <div>
                <label class="block text-[10px] text-slate-400 mb-0.5">Custom Sudo Command (Opsional):</label>
                <input
                  v-model="form.sftp_sudo_command"
                  type="text"
                  placeholder="sudo -n /usr/libexec/openssh/sftp-server"
                  class="w-full bg-boba-950 border border-boba-700 focus:border-boba-accent rounded px-2.5 py-1 text-xs text-slate-100 font-mono focus:outline-none"
                />
              </div>
            </div>

            <!-- ProxyJump / Bastion Host (Plan 3A) -->
            <div class="pt-2 border-t border-boba-800/60 space-y-1.5">
              <div class="flex items-center justify-between">
                <label class="text-xs font-medium text-slate-300 flex items-center space-x-1.5">
                  <Icon icon="lucide:route" class="w-3.5 h-3.5 text-cyan-400" />
                  <span>Jump Host / Bastion (ProxyJump, Opsional)</span>
                </label>
                <span
                  v-if="missingJumpHost"
                  class="px-1.5 py-0.5 rounded bg-rose-950/70 border border-rose-700/60 text-rose-300 text-[10px]"
                >
                  Jump host tidak ditemukan
                </span>
              </div>
              <select
                v-model="form.jump_host_id"
                class="w-full bg-boba-950 border border-boba-700 focus:border-boba-accent rounded-lg px-3 py-1.5 text-xs text-slate-100 focus:outline-none"
              >
                <option value="">Koneksi langsung (tanpa bastion)</option>
                <option
                  v-for="cand in availableJumpHosts"
                  :key="cand.id"
                  :value="cand.id"
                  :disabled="wouldCreateJumpCycle(form.id, cand.id, vaultStore.vault.sessions)"
                >
                  {{ cand.name || cand.host }} ({{ cand.username }}@{{ cand.host }}:{{ cand.port }}){{ wouldCreateJumpCycle(form.id, cand.id, vaultStore.vault.sessions) ? ' [loop / >3 hop]' : '' }}
                </option>
              </select>
              <p v-if="jumpChainResolution?.error" class="text-[10px] text-rose-300">
                {{ jumpChainResolution.error }}
              </p>
              <p v-else-if="jumpChainPreviewText" class="text-[10px] font-mono text-cyan-300/90 bg-cyan-950/30 border border-cyan-800/40 rounded px-2 py-1 break-all">
                {{ jumpChainPreviewText }}
              </p>
              <p v-else class="text-[10px] text-slate-500">
                Gunakan jika server berada di jaringan privat (mis. di belakang VPN WireGuard atau bastion). Contoh: pilih server publik sebagai Jump Host agar BOBA otomatis menembus ke server privat (maksimal 3 hop, host key diverifikasi di setiap hop).
              </p>
            </div>
          </div>
        </form>

        <!-- Tab 2: Custom Quick Commands for this Session -->
        <div v-show="activeTab === 'commands'" class="space-y-3">
          <div class="flex items-center justify-between">
            <span class="text-xs text-slate-400">Custom Quick Commands for this server</span>
            <button
              @click="addSnippet"
              type="button"
              class="px-2.5 py-1 bg-boba-800 hover:bg-boba-700 text-sky-400 rounded text-xs font-medium transition"
            >
              + Add Command
            </button>
          </div>

          <div v-if="!form.snippets || form.snippets.length === 0" class="p-6 text-center text-slate-500 border border-dashed border-boba-800 rounded-lg text-xs">
            No custom commands set for this session yet. Click "+ Add Command" above to add commands like <code class="text-sky-400 font-mono">pm2 restart all</code>, <code class="text-sky-400 font-mono">docker compose logs</code>, etc.
          </div>

          <div v-else class="space-y-2">
            <div
              v-for="(snp, idx) in form.snippets"
              :key="snp.id"
              class="p-3 bg-boba-950/60 border border-boba-800 rounded-lg space-y-2 relative group"
            >
              <div class="flex items-center justify-between space-x-2">
                <input
                  v-model="snp.title"
                  type="text"
                  placeholder="Command Title (e.g. Restart Docker)"
                  class="flex-1 bg-boba-900 border border-boba-700 focus:border-boba-accent rounded px-2 py-1 text-xs text-slate-200 focus:outline-none"
                />
                <button
                  @click="removeSnippet(idx)"
                  type="button"
                  class="text-slate-500 hover:text-rose-400 text-xs px-2 py-1 rounded transition"
                  title="Remove command"
                >
                  ✕
                </button>
              </div>

              <div>
                <input
                  v-model="snp.command"
                  type="text"
                  placeholder="Bash Command (e.g. docker compose restart\n)"
                  class="w-full bg-boba-900 border border-boba-700 focus:border-boba-accent rounded px-2 py-1 font-mono text-xs text-sky-300 focus:outline-none"
                />
              </div>

              <div>
                <input
                  v-model="snp.description"
                  type="text"
                  placeholder="Short description (optional)"
                  class="w-full bg-transparent border-none text-[11px] text-slate-500 focus:outline-none p-0"
                />
              </div>
            </div>
          </div>
        </div>
      </div>

      <div class="flex justify-end space-x-3 pt-3 border-t border-boba-800 shrink-0">
        <button
          type="button"
          @click="$emit('close')"
          class="px-4 py-2 border border-boba-700 hover:bg-boba-800 rounded-lg text-xs font-medium text-slate-300 transition"
        >
          Cancel
        </button>
        <button
          @click="handleSubmit"
          type="button"
          class="px-4 py-2 bg-boba-accent hover:bg-boba-accent-hover text-white rounded-lg text-xs font-medium transition shadow-md"
        >
          {{ isEditing ? 'Save Changes' : 'Create Session' }}
        </button>
      </div>
    </div>

    <!-- Vault Verification Overlay for Revealing SSH Password -->
    <div
      v-if="isVerifyModalOpen"
      class="fixed inset-0 bg-boba-950/85 backdrop-blur-sm z-50 flex items-center justify-center p-4"
      @click.self="closeVerifyModal"
    >
      <form
        class="bg-boba-900 border border-boba-700 rounded-xl max-w-sm w-full p-5 shadow-2xl space-y-4"
        @submit.prevent="submitVaultVerify"
      >
        <div class="flex items-center justify-between border-b border-boba-800 pb-2.5">
          <div class="flex items-center space-x-2">
            <Icon icon="lucide:shield-check" class="w-4 h-4 text-boba-accent" />
            <h4 class="text-sm font-bold text-slate-100">Verifikasi Vault</h4>
          </div>
          <button type="button" @click="closeVerifyModal" class="text-slate-400 hover:text-slate-200 text-xs">✕</button>
        </div>

        <p class="text-xs text-slate-400">
          Masukkan Master Password / PIN Vault Anda untuk menampilkan password SSH sesi <span class="text-slate-200 font-semibold">{{ form.name || form.host }}</span>.
        </p>

        <div>
          <label class="block text-[11px] font-semibold text-slate-300 mb-1">Master Password / PIN Vault</label>
          <input
            ref="verifyInputRef"
            v-model="verifyPinInput"
            type="password"
            placeholder="Ketik Master Password / PIN Vault..."
            autocomplete="current-password"
            class="w-full bg-boba-950 border border-boba-700 focus:border-boba-accent rounded-lg px-3 py-1.5 text-sm text-slate-100 focus:outline-none"
            @keydown.escape.stop.prevent="closeVerifyModal"
          />
        </div>

        <div
          v-if="verifyError"
          class="text-xs text-rose-400 bg-rose-950/40 border border-rose-900/50 rounded-lg px-2.5 py-2 flex items-center space-x-1.5"
        >
          <Icon icon="lucide:alert-circle" class="w-3.5 h-3.5 shrink-0" />
          <span>{{ verifyError }}</span>
        </div>

        <div class="flex justify-end space-x-2 pt-2 border-t border-boba-800">
          <button
            type="button"
            @click="closeVerifyModal"
            class="px-3 py-1.5 border border-boba-700 hover:bg-boba-800 rounded-lg text-xs text-slate-300 transition cursor-pointer"
          >
            Batal
          </button>
          <button
            type="submit"
            class="px-3.5 py-1.5 bg-boba-accent hover:bg-boba-accent-hover text-white rounded-lg text-xs font-semibold transition cursor-pointer flex items-center space-x-1.5"
          >
            <Icon icon="lucide:eye" class="w-3.5 h-3.5" />
            <span>Tampilkan Password</span>
          </button>
        </div>
      </form>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, watch, computed, nextTick } from 'vue';
import { Icon } from '@iconify/vue';
import { useVaultStore } from '../stores/vaultStore.js';
import { useDialogStore } from '../stores/dialogStore.js';
import { resolveJumpChain, wouldCreateJumpCycle, formatJumpChainPreview } from '../utils/fleetManager.js';
import type { SshSessionConfig } from '../types/index.js';

const props = defineProps<{
  isOpen: boolean;
  sessionToEdit?: SshSessionConfig | null;
  folderId?: string | null;
}>();

const emit = defineEmits(['close']);
const vaultStore = useVaultStore();
const dialogStore = useDialogStore();

const activeTab = ref<'general' | 'commands'>('general');
const isEditing = computed(() => !!props.sessionToEdit);
const requiresVaultVerifyToReveal = computed(
  () => isEditing.value && Boolean(props.sessionToEdit?.password)
);

const passwordRevealed = ref(false);
const isVerifyModalOpen = ref(false);
const verifyPinInput = ref('');
const verifyError = ref('');
const verifyInputRef = ref<HTMLInputElement | null>(null);

const rawKeyInput = ref('');
const keyPassphrase = ref('');

const form = ref<SshSessionConfig>({
  id: '',
  folder_id: null,
  name: '',
  host: '',
  port: 22,
  username: 'root',
  auth_type: 'password',
  password: '',
  key_id: undefined,
  sftp_auto_open: false,
  sftp_sudo: false,
  sftp_sudo_command: '',
  jump_host_id: '',
  snippets: [],
});

const availableJumpHosts = computed(() => {
  return vaultStore.vault.sessions.filter((s) => s.id !== form.value.id);
});

const missingJumpHost = computed(() => {
  const jid = form.value.jump_host_id?.trim();
  if (!jid) return false;
  return !vaultStore.vault.sessions.some((s) => s.id === jid);
});

const jumpChainResolution = computed(() => {
  if (!form.value.jump_host_id?.trim()) return null;
  return resolveJumpChain(form.value, vaultStore.vault.sessions, vaultStore.vault.keys);
});

const jumpChainPreviewText = computed(() => {
  if (!jumpChainResolution.value || jumpChainResolution.value.error) return '';
  return formatJumpChainPreview(form.value, jumpChainResolution.value.chainSessions);
});

watch(
  () => props.isOpen,
  (val) => {
    passwordRevealed.value = false;
    isVerifyModalOpen.value = false;
    verifyPinInput.value = '';
    verifyError.value = '';
    if (val) {
      activeTab.value = 'general';
      if (props.sessionToEdit) {
        form.value = JSON.parse(JSON.stringify(props.sessionToEdit));
        if (!form.value.snippets) form.value.snippets = [];
        if (form.value.sftp_sudo === undefined) form.value.sftp_sudo = false;
        if (!form.value.sftp_sudo_command) form.value.sftp_sudo_command = '';
        if (!form.value.jump_host_id) form.value.jump_host_id = '';
      } else {
        form.value = {
          id: `sess_${Date.now()}_${Math.random().toString(36).substring(2, 6)}`,
          folder_id: props.folderId || null,
          name: '',
          host: '',
          port: 22,
          username: 'root',
          auth_type: 'password',
          password: '',
          key_id: vaultStore.vault.keys[0]?.id || undefined,
          sftp_auto_open: false,
          sftp_sudo: false,
          sftp_sudo_command: '',
          snippets: [
            {
              id: `snp_${Date.now()}_1`,
              title: 'Check CPU & RAM',
              command: 'top -b -n 1 | head -n 20\n',
              description: 'Resource usage',
            },
            {
              id: `snp_${Date.now()}_2`,
              title: 'Check Disk Space',
              command: 'df -h\n',
              description: 'Storage usage',
            }
          ],
        };
        rawKeyInput.value = '';
        keyPassphrase.value = '';
      }
    }
  },
  { immediate: true }
);

function handleTogglePasswordVisibility() {
  if (passwordRevealed.value) {
    passwordRevealed.value = false;
    return;
  }
  if (!requiresVaultVerifyToReveal.value) {
    passwordRevealed.value = true;
    return;
  }
  verifyPinInput.value = '';
  verifyError.value = '';
  isVerifyModalOpen.value = true;
  nextTick(() => {
    verifyInputRef.value?.focus();
  });
}

function closeVerifyModal() {
  isVerifyModalOpen.value = false;
  verifyPinInput.value = '';
  verifyError.value = '';
}

function submitVaultVerify() {
  verifyError.value = '';
  if (!vaultStore.isUnlocked) {
    verifyError.value = 'Vault sedang terkunci.';
    return;
  }
  if (!verifyPinInput.value) {
    verifyError.value = 'Masukkan Master Password / PIN Vault terlebih dahulu.';
    return;
  }
  if (!vaultStore.verifyMasterPassword(verifyPinInput.value)) {
    verifyError.value = 'Master Password / PIN Vault salah.';
    verifyInputRef.value?.select();
    return;
  }
  passwordRevealed.value = true;
  closeVerifyModal();
}

async function copySshPassword() {
  if (!passwordRevealed.value || !form.value.password) return;
  try {
    await navigator.clipboard.writeText(form.value.password);
    dialogStore.showToast('Password SSH disalin ke clipboard', 'success');
  } catch {
    dialogStore.showToast('Gagal menyalin password SSH', 'error');
  }
}

function addSnippet() {
  if (!form.value.snippets) form.value.snippets = [];
  form.value.snippets.push({
    id: `snp_${Date.now()}_${Math.random().toString(36).substring(2, 6)}`,
    title: 'New Command',
    command: 'echo "Hello"\n',
    description: '',
  });
}

function removeSnippet(index: number) {
  if (form.value.snippets) {
    form.value.snippets.splice(index, 1);
  }
}

function handleFileInput(event: Event) {
  const target = event.target as HTMLInputElement;
  if (target.files && target.files[0]) {
    const file = target.files[0];
    const reader = new FileReader();
    reader.onload = (e) => {
      rawKeyInput.value = (e.target?.result as string) || '';
    };
    reader.readAsText(file);
  }
}

async function handleSubmit() {
  if (!form.value.name || !form.value.host || !form.value.username) {
    activeTab.value = 'general';
    await dialogStore.alert({
      title: 'Incomplete Information',
      description: 'Please fill in Session Name, Host, and Username before saving.',
      variant: 'warning',
    });
    return;
  }

  if (jumpChainResolution.value?.error && !missingJumpHost.value) {
    activeTab.value = 'general';
    await dialogStore.alert({
      title: 'Konfigurasi ProxyJump Tidak Valid',
      description: jumpChainResolution.value.error,
      variant: 'warning',
    });
    return;
  }

  // If using key auth and inputted raw key, save key to vault first
  if (form.value.auth_type === 'key' && !form.value.key_id && rawKeyInput.value.trim()) {
    const keyId = `key_${Date.now()}`;
    await vaultStore.saveKey({
      id: keyId,
      name: `${form.value.name} Key`,
      private_key: rawKeyInput.value.trim(),
      passphrase: keyPassphrase.value || undefined,
    });
    form.value.key_id = keyId;
  }

  // Ensure commands ending with newline
  if (form.value.snippets) {
    form.value.snippets.forEach(s => {
      if (s.command && !s.command.endsWith('\n')) {
        s.command += '\n';
      }
    });
  }

  await vaultStore.saveSession({
    ...form.value,
    jump_host_id: form.value.jump_host_id || undefined,
  });
  emit('close');
}
</script>
